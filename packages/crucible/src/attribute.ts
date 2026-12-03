type AttributeValue = string | number | boolean | Vector3 | Color3;

export interface Attribute<T> {
	(): T;
}

export function attribute<T extends AttributeValue>(): Attribute<T>;
export function attribute(fallback: number): Attribute<number>;
export function attribute(fallback: string): Attribute<string>;
export function attribute(fallback: boolean): Attribute<boolean>;
export function attribute<T extends AttributeValue | undefined>(fallback: T): Attribute<T>;
export function attribute(_fallback?: AttributeValue): Attribute<AttributeValue | undefined> {
	error("attribute() was not compiled by the Crucible compiler; use crucible build");
}
