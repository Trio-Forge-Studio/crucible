import type { ObjectState } from "./state";

interface Claim {
	readonly state: ObjectState;
	readonly args: readonly unknown[];
}

const claims = new Map<thread, Claim>();
/** @internal */
export function setClaim(state: ObjectState, args: readonly unknown[]) {
	claims.set(coroutine.running(), { state, args });
}
/** @internal */
export function readClaim(): ObjectState | undefined {
	return readConstruction()?.state;
}
/** @internal */
export function readConstruction(): Claim | undefined {
	return claims.get(coroutine.running());
}
/** @internal */
export function clearClaim(thread = coroutine.running()) {
	claims.delete(thread);
}
