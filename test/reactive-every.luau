local spec = require("../packages/crucible/lune")
local realm = require("./lib/reactive-world")
local life = require("./lib/reactive-life")
local Heartbeat = spec.engine.FrameEvent.Heartbeat

local function useEngine(w)
	w.graph.module("internal/binding").useEngine(w.engine.port)
end

return {
	["every waits, runs once after a long frame and carries the remainder"] = function()
		local r = realm()
		useEngine(r)
		local calls = 0
		local stop
		local close = r.root(function()
			stop = r.api.every(1, function()
				calls += 1
			end)
		end)
		spec.eq(calls, 0, "creation does not call")
		r.engine.frame(Heartbeat, 0.5)
		spec.eq(calls, 0, "half an interval does not call")
		r.engine.frame(Heartbeat, 0.5)
		spec.eq(calls, 1, "the first full interval calls")
		r.engine.frame(Heartbeat, 3.75)
		spec.eq(calls, 2, "a hitch calls only once")
		r.engine.frame(Heartbeat, 0.25)
		spec.eq(calls, 3, "the hitch's remainder counts toward the next call")
		stop()
		stop()
		r.engine.frame(Heartbeat, 1)
		spec.eq(calls, 3, "dispose stops the interval")
		close()
	end,
	["every can repeat at a finite period smaller than the frame delta"] = function()
		local r = realm()
		useEngine(r)
		local calls = 0
		local close = r.root(function()
			r.api.every(1e-320, function()
				calls += 1
			end)
		end)
		r.engine.frame(Heartbeat, 1)
		r.engine.frame(Heartbeat, 1)
		spec.eq(calls, 2, "a tiny interval continues ticking once per frame")
		close()
	end,
	["every releases each callback's resources before the next call and at scope end"] = function()
		local r = realm()
		useEngine(r)
		local events = {}
		local close = r.root(function()
			r.api.every(1, function()
				table.insert(events, "call")
				r.api.own(function()
					table.insert(events, "release")
				end)
			end)
		end)
		r.engine.frame(Heartbeat, 1)
		r.engine.frame(Heartbeat, 1)
		spec.list(events, { "call", "release", "call" }, "the previous call released before the next one")
		close()
		r.engine.frame(Heartbeat, 1)
		spec.list(events, { "call", "release", "call", "release" }, "ending the scope releases and stops everything")
	end,
	["every belongs to the enable interval or the generation where it was created"] = function()
		local w = life()
		useEngine(w)
		local object = w.make("Door", {
			awake = function()
				w.api.every(1, function()
					w.log("awake tick")
				end)
			end,
			onEnable = function()
				w.api.every(1, function()
					w.log("enabled tick")
				end)
			end,
		})
		w.boot(object)
		local mark = #w.events
		w.engine.frame(Heartbeat, 1)
		spec.list(w.since(mark), { "awake tick", "enabled tick" }, "both intervals run after boot")
		w.life.request(object, w.Want.Disabled)
		mark = #w.events
		w.engine.frame(Heartbeat, 1)
		spec.list(w.since(mark), { "awake tick" }, "only the generation's interval runs after disable")
		w.life.request(object, w.Want.Destroyed)
		mark = #w.events
		w.engine.frame(Heartbeat, 1)
		spec.list(w.since(mark), {}, "destroy stops the generation's interval")
	end,
	["every faults its owning object on a throw or yield"] = function()
		for _, failure in { "timer error", "yielded" } do
			local w = life()
			useEngine(w)
			local calls = 0
			local object = w.make("Door", {
				awake = function()
					w.api.every(1, function()
						calls += 1
						if failure == "yielded" then
							coroutine.yield()
						end
						error(failure)
					end)
				end,
			})
			w.boot(object)
			local mark = #w.events
			w.engine.frame(Heartbeat, 1)
			spec.list(w.since(mark), { "onDisable:Door", "onDestroy:Door", "ended:Door" }, "fault ends the object")
			spec.has(object.fault and object.fault.error, failure, "the fault carries the callback's failure")
			w.engine.frame(Heartbeat, 1)
			spec.eq(calls, 1, "fault stops the interval")
		end
	end,
	["every logs a root callback failure and keeps ticking"] = function()
		local r = realm()
		useEngine(r)
		local owner = r.api.lifetime()
		local calls = 0
		owner:run(function()
			r.api.every(1, function()
				calls += 1
				if calls == 1 then
					error("root timer error")
				end
			end)
		end)
		r.engine.frame(Heartbeat, 1)
		r.engine.frame(Heartbeat, 1)
		spec.eq(r.logged("root timer error"), 1, "the root's failure was reported")
		spec.eq(calls, 2, "the root kept ticking")
		owner["end"](owner)
		r.engine.frame(Heartbeat, 1)
		spec.eq(calls, 2, "ending the handle stops the interval")
	end,
	["every rejects invalid periods and needs a live owner to subscribe"] = function()
		local r = realm()
		local owner = r.api.lifetime()
		for _, seconds in { 0, -1, math.huge, 0 / 0, "one" } do
			local ok, err = pcall(r.api.every, seconds, function() end)
			spec.eq(ok, false, "invalid period throws")
			spec.has(err, `finite interval above zero, got {seconds}`, "the error names the invalid value")
		end
		local ok, err = pcall(r.api.every, 1, function() end)
		spec.eq(ok, false, "ownerless creation throws")
		spec.has(err, "every() needs an owner", "the error names the API and the missing owner")
		owner["end"](owner)
		owner:run(function()
			local stop = r.api.every(1, function()
				error("an ended owner's interval ran")
			end)
			stop()
			stop()
		end)
	end,
}
