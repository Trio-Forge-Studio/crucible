import { inject, Subsystem } from "@trioforge/crucible";
import type { Store, StoreStatus } from "./store";

export class Controller extends Subsystem {
	private readonly status = inject<StoreStatus>();
	private readonly storeField = inject<Store>();

	public constructor(private readonly store: Store) {
		super();
	}
	protected override awake() {
		assert(this.store.ready, "S2 dependency must be awake");
		assert(this.storeField.ready, "S2 injected Store must be awake");
		assert(this.status.awakeInstance === this.status, "S2 field dependency must be the awake StoreStatus");
		print("S2 controller awake");
	}
	protected override start() {
		print("S2 controller start");
	}
	protected override onShutdown() {
		print("S2 controller shutdown");
	}
}
