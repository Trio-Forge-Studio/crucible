mod support;

use crucible_compiler::Failure;
use support::Game;

#[test]
fn frame_hooks_and_run_service_calls_require_hot_names() {
    let game = Game::new();
    game.write(
        "src/client/spinner.tsx",
        r#"import { CrucibleBehaviour, Subsystem } from "@trioforge/crucible";
export abstract class Base extends Subsystem {
    protected override update() {}
}
export class Spinner extends Base {
    // oxlint-disable-next-line fragile-delivery/frame-hooks
    protected override update() { print({}); }
    protected override preRender() {}
}
export class Part extends CrucibleBehaviour<"Part"> {
    protected override fixedUpdate() {}
    protected override lateUpdate() {}
}
export class Unrelated { update() {} }
"#,
    );
    game.write(
        "src/client/input.client.ts",
        r#"const run = game.GetService("RunService");
const heartbeat = run.Heartbeat;
const step = () => {};
heartbeat.Connect(step);
run["PostSimulation"].ConnectParallel(step);
run.Stepped.Once(step);
export function attach() {
    run.PreSimulation.Connect(step);
    run.RenderStepped.Connect(step);
    run.PreRender.Connect(step);
    run.PreAnimation.Connect(step);
    run["BindToRenderStep"]("input", 1, step);
}
game.GetService("Players").PlayerAdded.Connect(step);
const other = { BindToRenderStep: step };
other.BindToRenderStep();
"#,
    );
    let Err(Failure::Crucible(diagnostics)) = game.try_compile() else { panic!("the rules fail the compile") };
    let locations =
        |code| diagnostics.iter().filter(|d| d.code == code).map(|d| (game.relative(d), d.line)).collect::<Vec<_>>();
    let expected = (4..=6)
        .chain(8..=12)
        .map(|line| ("src/client/input.client.ts".to_owned(), line))
        .chain([3, 7, 8, 11, 12].map(|line| ("src/client/spinner.tsx".to_owned(), line)))
        .collect::<Vec<_>>();
    assert_eq!(locations(90043), expected);
    assert_eq!(locations(90044), [("src/client/spinner.tsx".to_owned(), 7)]);
    assert!(diagnostics.iter().any(|d| d.message == "CRU043: Spinner overrides update, which runs every frame. Rename src/client/spinner.tsx to src/client/spinner.hot.tsx."));
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.ends_with("Rename src/client/input.client.ts to src/client/input.hot.client.ts."))
    );
}

#[test]
fn hot_functions_report_the_luau_allocations() {
    let game = Game::new();
    let source = r#"const values = [1, 2];
const readonlyValues: readonly number[] = values;
const object = { count: 1 };
const identity = (value: number) => value;
const positive = (value: number): value is number => value > 0;
class Owned {}
export function collect(name: string, ...args: number[]) { // fires
    // oxlint-disable-next-line no-alloc-in-hot
    print({ count: 1 }); // fires
    print([1, 2]); // fires
    print(new Owned()); // fires
    print(new Map<string, number>()); // fires
    print(new Set<number>()); // fires
    print({ ...object }); // fires twice
    print(...values); // fires
    const [first, ...others] = values; // fires
    const callback = () => print(first); // fires
    function nested() {} // fires
    print(`${name}`); // fires
    print(name + name); // fires
    name += name; // fires
    print(values.map(identity)); // fires
    print(readonlyValues.map(identity)); // fires
    print(values["filter"](positive)); // fires
    print(values.mapFiltered(identity)); // fires
    print(values.filterUndefined()); // fires
    print(values.join()); // fires
    const sameName = object.count + 1;
    for (const value of values) print(value);
    let [a, b] = values;
    [a, b] = values;
    const vector = new Vector3(a, b, sameName);
    print(new CFrame(vector).mul(CFrame.Angles(a, b, 0)));
    print(`unchanged`, others, args, callback, nested);
}
"#;
    game.write("src/server/collect.hot.ts", source);
    let expected = source
        .lines()
        .enumerate()
        .flat_map(|(i, line)| {
            let count = if line.ends_with("// fires twice") { 2 } else { usize::from(line.ends_with("// fires")) };
            std::iter::repeat_n(i as u32 + 1, count)
        })
        .collect::<Vec<_>>();
    let found = game.facts().diagnostics.iter().filter(|d| d.code == 90044).map(|d| d.line).collect::<Vec<_>>();
    assert_eq!(found, expected);
}

#[test]
fn module_setup_and_cold_lifecycle_bodies_may_allocate() {
    let game = Game::new();
    game.write(
        "src/server/spinner.hot.ts",
        r#"import { CrucibleBehaviour, Subsystem } from "@trioforge/crucible";
const frames = [1, 2];
export class Spinner extends CrucibleBehaviour<"Spinner"> {
    private work = { count: 0 };
    constructor() { super(); print([1]); }
    protected override awake() { print([1]); }
    protected override start() { print([1]); }
    protected override onEnable() { print([1]); }
    protected override onDisable() { print([1]); }
    protected override onDestroy() { print([1]); }
    protected override update() {
        for (const frame of frames) this.work.count += frame;
    }
}
export class Server extends Subsystem {
    protected override onShutdown() { print([1]); }
}
"#,
    );
    game.write("src/server/utility.ts", r#"export class Unrelated { update() { return [1, 2]; } }"#);
    game.compile();
}

#[test]
fn boot_globs_and_imports_keep_hot_modules_distinct() {
    let game = Game::new();
    game.config(|config| {
        config["compilerOptions"]["jsx"] = serde_json::json!("react");
        config["compilerOptions"]["jsxFactory"] = serde_json::json!("Vide.jsx");
    });
    game.write(
        "src/server/cheats.hot.tsx",
        r#"import { Subsystem } from "@trioforge/crucible";
export class Cheats extends Subsystem { protected override update() {} }
"#,
    );
    game.write("src/server/cheats.ts", "export const disabled = false;");
    game.write(
        "src/server/main.hot.server.ts",
        r#"import { boot } from "@trioforge/crucible/server";
import { Cheats } from "./cheats.hot";
import { disabled } from "./cheats";
game.GetService("RunService").Heartbeat.Connect(() => print(disabled));
boot({ load: ["src/server/cheats.hot.tsx", "src/server/*.hot.tsx"] });
print(Cheats);
"#,
    );
    let luau = game.luau("server/main.hot.server.luau");
    for expected in [
        r#""cheats.hot""#,
        r#""cheats""#,
        "crucible-path:ServerScriptService/TS/cheats.hot",
        "crucible-path:ServerScriptService/TS/*.hot",
    ] {
        assert!(luau.contains(expected), "{expected}:\n{luau}");
    }
    let instances = game.instances().unwrap();
    for (file, instance) in
        [("main.hot.server.luau", "main.hot"), ("cheats.hot.luau", "cheats.hot"), ("cheats.luau", "cheats")]
    {
        let rbx = instances.rbx_path(&game.dir.join("out/server").join(file)).unwrap();
        assert_eq!(rbx, ["ServerScriptService", "TS", instance]);
    }
}

#[test]
fn package_mode_skips_the_hot_rules() {
    let game = Game::new();
    game.remove("default.project.json");
    game.main(r#"game.GetService("RunService").Heartbeat.Connect(() => print("frame"));"#);
    game.write("src/server/helpers.hot.ts", "export function helper() { return [1]; }");
    assert_eq!(game.found(), Vec::<String>::new());
}
