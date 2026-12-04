local spec = require("../packages/crucible/lune")
local Backend = require("./lib/config-backend")
local realm = require("./lib/reactive-world")

local function server(r, port)
	local function signal(connect)
		return {
			Connect = function(_, listener)
				return { Disconnect = connect(listener) }
			end,
		}
	end
	local services = {
		RunService = {
			IsServer = function()
				return true
			end,
		},
		Players = {
			GetPlayers = port.players,
			PlayerAdded = signal(port.onPlayerAdded),
			PlayerRemoving = signal(port.onPlayerRemoving),
		},
	}
	return r.graph.module("server", {
		game = {
			GetService = function(_, name)
				return assert(services[name], `unexpected service {name}`)
			end,
		},
	})
end

return {
	["the server tracks existing players, joiners, and rejoins until disposed"] = function()
		local r = realm()
		local backend = Backend.new()
		local first = backend:join(1)
		local value = r.charm.atom(10)
		local handles, runs, cleaned = {}, {}, {}
		local entry = server(r, backend.port)
		spec.eq(r.api.forEachPlayer, nil, "the shared entry has no player API")
		local dispose = entry.forEachPlayer(function(player, life)
			handles[player] = life
			r.api.effect(function()
				runs[player] = value()
			end)
			r.api.onCleanup(function()
				cleaned[player] = (cleaned[player] or 0) + 1
			end)
		end)
		local second = backend:join(2)
		spec.eq(runs[first], 10, "setup runs for a player already present")
		spec.eq(runs[second], 10, "setup runs for a player who joins")
		backend.leaving.fire({ UserId = 1 })
		spec.eq(handles[first].ended, false, "an untracked instance with the same user ID changes nothing")
		backend:leave(first)
		spec.eq(handles[first].ended, true, "leaving ends the player's lifetime")
		spec.eq(cleaned[first], 1, "leaving runs the player's cleanup")
		value(20)
		spec.eq(runs[first], 10, "the departed player's effect stops")
		spec.eq(runs[second], 20, "the other player's effect still runs")

		local rejoined = backend:join(1)
		spec.eq(runs[rejoined], 20, "rejoining starts a new effect")
		spec.eq(handles[rejoined].ended, false, "rejoining gets a live lifetime")
		assert(handles[rejoined] ~= handles[first], "rejoining gets a new lifetime")
		dispose()
		dispose()
		spec.eq(cleaned[second], 1, "dispose releases a current player once")
		spec.eq(cleaned[rejoined], 1, "dispose releases the rejoined player once")
		spec.eq(backend:playerListeners(), 0, "dispose disconnects both subscriptions")
		local late = backend:join(3)
		spec.eq(handles[late], nil, "no setup runs after dispose")
	end,
	["both signals are subscribed before listing players and an announced player gets one setup"] = function()
		local r = realm()
		local backend = Backend.new()
		local player = backend:join(1)
		local port = table.clone(backend.port)
		port.players = function()
			spec.eq(backend:playerListeners(), 2, "both signals are connected before the snapshot")
			backend.joined.fire(player)
			return backend.port.players()
		end
		local setups = 0
		local entry = server(r, port)
		local stopOwner = r.root(function()
			entry.forEachPlayer(function(_, life)
				setups += 1
				life:onCleanup(function()
					setups -= 1
				end)
			end)
		end)
		spec.eq(setups, 1, "the announced player gets one setup")
		stopOwner()
		spec.eq(setups, 0, "the owner ends player lifetimes")
		spec.eq(backend:playerListeners(), 0, "the owner disconnects both subscriptions")
		backend:join(2)
		spec.eq(setups, 0, "no setup runs after the owner ends")
	end,
	["a player who leaves during initial setup is skipped"] = function()
		local r = realm()
		local backend = Backend.new()
		local first = backend:join(1)
		local leaving = backend:join(2)
		local entry = server(r, backend.port)
		local setups = {}
		local dispose = entry.forEachPlayer(function(player)
			table.insert(setups, player.UserId)
			if player == first then
				backend:leave(leaving)
			end
		end)
		spec.list(setups, { 1 }, "the snapshot does not set up a departed player")
		backend:join(2)
		spec.list(setups, { 1, 2 }, "a rejoin still gets set up")
		dispose()
	end,
	["an initial setup failure releases every player and rethrows"] = function()
		local r = realm()
		local backend = Backend.new()
		backend:join(1)
		backend:join(2)
		backend:join(3)
		local started, cleaned = {}, {}
		local failure = "initial player setup failed"
		local entry = server(r, backend.port)
		local ok, err = pcall(entry.forEachPlayer, function(player)
			table.insert(started, player.UserId)
			r.api.onCleanup(function()
				cleaned[player.UserId] = true
			end)
			if player.UserId == 2 then
				error(failure)
			end
		end)
		spec.eq(ok, false, "the call fails")
		spec.has(err, failure, "the call rethrows the setup failure")
		spec.list(started, { 1, 2 }, "no setup runs after the failure")
		spec.eq(cleaned[1], true, "the previous player is released")
		spec.eq(cleaned[2], true, "the failing player is released")
		spec.eq(backend:playerListeners(), 0, "failure disconnects both subscriptions")
	end,
	["a joining player's setup failure ends only that player's lifetime"] = function()
		local r = realm()
		local backend = Backend.new()
		local first = backend:join(1)
		local handles, cleaned = {}, {}
		local failure = "joining player setup failed"
		local entry = server(r, backend.port)
		local dispose = entry.forEachPlayer(function(player, life)
			handles[player.UserId] = life
			r.api.onCleanup(function()
				cleaned[player.UserId] = (cleaned[player.UserId] or 0) + 1
			end)
			if player.UserId == 2 then
				error(failure)
			end
		end)
		local ok, err = pcall(backend.join, backend, 2)
		spec.eq(ok, false, "the signal handler fails")
		spec.has(err, failure, "the signal handler rethrows the setup failure")
		spec.eq(handles[2].ended, true, "the failing player's lifetime ends")
		spec.eq(cleaned[2], 1, "the failing player is released")
		spec.eq(handles[first.UserId].ended, false, "the first player's lifetime remains live")
		backend.joined.fire(backend.players[2])
		spec.eq(cleaned[2], 1, "a repeat announcement does not retry the failed setup")
		backend:leave(backend.players[2])
		spec.eq(cleaned[2], 1, "leaving does not repeat the failed player's cleanup")
		backend:join(3)
		spec.eq(handles[3].ended, false, "the next player still gets set up")
		dispose()
		spec.eq(cleaned[2], 1, "dispose does not repeat the failed player's cleanup")
	end,
	["an ended owner skips subscriptions and setup"] = function()
		local r = realm()
		local owner = r.api.lifetime()
		owner["end"](owner)
		local function unexpected()
			error("unexpected player source or setup call")
		end
		local entry = server(r, {
			players = unexpected,
			onPlayerAdded = unexpected,
			onPlayerRemoving = unexpected,
		})
		local dispose = owner:run(function()
			return entry.forEachPlayer(unexpected)
		end)
		dispose()
		dispose()
	end,
}
