import { Subsystem } from "@trioforge/crucible";

const messages = ["S2 render 1", "S2 render 2", "S2 render 3", "S2 render 4", "S2 render 5"];

export class Renderer extends Subsystem {
	public static readonly renderPriority = 201;
	private frames = 0;
	protected override awake() {
		print("S2 renderer awake");
	}
	protected override start() {
		print("S2 renderer start");
	}
	protected override preRender(_dt: number) {
		const message = messages[this.frames++];
		if (message !== undefined) print(message);
	}
}
