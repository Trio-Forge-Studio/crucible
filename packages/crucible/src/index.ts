export { Subsystem } from "./subsystem";
export type { CrucibleObject } from "./crucible-object";
export type { All } from "./all";
export { inject } from "./inject";
export { attribute, type Attribute } from "./attribute";
export { CrucibleBehaviour, type BehaviourClass } from "./crucible-behaviour";

export interface BootOptions {
	readonly load: readonly string[];
	readonly fixedRate?: number;
}

export { Logging, LogLevel } from "./logging";
export type { Logger, LogRecord, LogSink, SinkSubscription, LogContext, LogProperties } from "./logging";

export { effect, watch, every, scope, lifetime, onCleanup, own } from "./reactive";
export type { Lifetime, Ownable } from "./reactive";

export { replicated, replicatedPerPlayer, syncStatus } from "./replicated";
export type { Replicated, ReplicatedPerPlayer, SyncStatus } from "./replicated";

export { toServer, toClient, askServer, receive, ClientReady } from "./network";
export type {
	ToServer,
	ToClient,
	AskServer,
	Receiver,
	ReceiveTarget,
	ReceiveCallback,
	ReceiveOptions,
	AskResult,
	AskFailure,
	AskOptions,
	ToServerOptions,
	PayloadArgs,
	f32,
	f64,
	u8,
	u16,
	u32,
} from "./network";

export type { ProductHandle, RetiredProductHandle, PassHandle, BadgeHandle } from "./experience";

export { profileStore, serverOnly, replicatedPaths } from "./data";
export type {
	ProfileStore,
	ProfileOptions,
	ServerOnly,
	ProfileData,
	ClientData,
	Profile,
	ClientProfile,
	DataHandle,
	ReadHandle,
	WriteHandle,
	ArrayWrites,
	ReservedName,
	Json,
	JsonRecord,
	Migration,
	VersionedRecord,
} from "./data";

export { migrationDelete, migrationReplace } from "./migrations";
export type { MigrationPatch, MigrationDelete, MigrationReplacement } from "./migrations";
