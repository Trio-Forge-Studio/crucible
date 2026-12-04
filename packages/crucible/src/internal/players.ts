import { lifetime, type Lifetime } from "../reactive";
import type { Disconnect } from "./port";

interface PlayerSource {
	readonly players: () => readonly Player[];
	readonly onPlayerAdded: (listener: (player: Player) => void) => Disconnect;
	readonly onPlayerRemoving: (listener: (player: Player) => void) => Disconnect;
}

/** @internal */
export function trackPlayers(source: PlayerSource, setup: (player: Player, life: Lifetime) => void): () => void {
	const outer = lifetime();
	const dispose = () => outer.end();
	if (outer.ended) return dispose;

	const lifetimes = new Map<Player, Lifetime>();
	let departed: Set<Player> | undefined = new Set();
	function remove(player: Player) {
		departed?.add(player);
		const life = lifetimes.get(player);
		if (life === undefined) return;
		lifetimes.delete(player);
		life.end();
	}

	function add(player: Player) {
		if (outer.ended || lifetimes.has(player) || departed?.has(player)) return;
		const life = outer.run(lifetime);
		lifetimes.set(player, life);
		const [ok, err] = pcall(() => life.run(() => setup(player, life)));
		if (ok) return;
		life.end();
		error(err, 0);
	}

	const [ok, err] = pcall(() => {
		outer.own(source.onPlayerAdded(add));
		outer.own(source.onPlayerRemoving(remove));
		for (const player of source.players()) add(player);
	});
	departed = undefined;
	if (!ok) {
		dispose();
		error(err, 0);
	}
	return dispose;
}
