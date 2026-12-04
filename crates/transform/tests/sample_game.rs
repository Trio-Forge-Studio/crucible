mod support;

use std::path::{Path, PathBuf};

use crucible_compiler::{InstanceMap, Target, VirtualModule};
use crucible_transform::{Attribute, Check, Class, ClassKind, Dependency, IconAtlas, IconMode, IconRect};
use support::{Analysis, repo};

fn sample_place() -> (InstanceMap, PathBuf) {
    let dir = repo().join("examples/sample-game");
    (support::instances(&dir.join("default.project.json")), dir.join("include"))
}

fn analyze(tsconfig: &str, target: Target<'_>) -> Analysis {
    support::analyze(&repo().join(tsconfig), target).unwrap_or_else(|diagnostics| {
        let listed: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
        panic!(
            "{tsconfig} checks without diagnostics:
{}",
            listed.join(
                "
"
            )
        )
    })
}

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("the source directory exists") {
        let path = entry.expect("the entry is readable").path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            sources(&path, out);
        } else if (name.ends_with(".ts") || name.ends_with(".tsx")) && !name.ends_with(".d.ts") {
            out.push(name);
        }
    }
}

fn assert_complete(facts: &Analysis, src: &str) {
    let unanswered: Vec<String> = facts.unanswered.iter().map(|u| format!("{u:?}")).collect();
    assert!(
        unanswered.is_empty(),
        "every site is answered:
{}",
        unanswered.join(
            "
"
        )
    );
    let suffix = |path: &str| path.rsplit_once(src).map(|(_, rest)| format!("{src}{rest}"));
    let mut expected = Vec::new();
    sources(&repo().join(src), &mut expected);
    let mut expected: Vec<Option<String>> = expected.iter().map(|path| suffix(path)).collect();
    let mut tables: Vec<Option<String>> = facts.files.iter().map(|f| suffix(&f.path)).collect();
    expected.sort();
    tables.sort();
    assert_eq!(tables, expected, "every source file has one fact table and nothing else does");
}

fn class(facts: &Analysis, file: &str) -> Class {
    assert!(facts.files.iter().any(|f| f.path.ends_with(file)), "{file} has facts");
    let classes = facts.crucible.classes(file);
    assert_eq!(classes.len(), 1, "{file} registers one class");
    classes.into_iter().next().unwrap()
}

#[test]
fn sample_game_checks_and_every_site_is_answered() {
    assert!(
        repo().join("packages/crucible/out/index.d.ts").is_file(),
        "packages/crucible/out exists; run pnpm build first"
    );
    let (instances, include) = sample_place();
    let facts = analyze(
        "examples/sample-game/tsconfig.json",
        Target::Game { instances: &instances, include: &include, modules: &[] },
    );
    assert_complete(&facts, "examples/sample-game/src");

    let id = |module: &str| format!("@trioforge/crucible-sample-game/{module}").into_boxed_str();
    let controller = class(&facts, "/server/systems/controller.ts");
    assert_eq!(controller.kind, ClassKind::Subsystem, "Controller is a subsystem");
    assert_eq!(controller.id, Some(id("server/systems/controller:Controller")), "Controller's type id");
    assert_eq!(
        controller.deps,
        [
            Dependency::One(id("server/systems/store:Store")),
            Dependency::One(id("server/systems/store:StoreStatus")),
            Dependency::One(id("server/systems/store:Store")),
        ],
        "Controller lists its constructor parameter before its fields"
    );
    assert_eq!(controller.field_start, Some(1), "Controller has one constructor parameter");

    let member = class(&facts, "/server/systems/member.ts");
    assert_eq!(member.kind, ClassKind::Behaviour, "Member is a behaviour");
    assert_eq!(member.tag.as_deref(), Some("S2Member"), "Member's tag");
    assert_eq!(member.instance, ["Part".into()], "Member binds to parts");
    assert_eq!(
        member.attributes,
        [
            Attribute { field: "identity".into(), check: Check::String, required: true },
            Attribute { field: "speed".into(), check: Check::Number, required: false },
        ],
        "Member's attributes, with speed defaulted"
    );
}

#[test]
fn the_sample_game_compiles_with_its_registrations_and_boot_globs() {
    let (instances, include) = sample_place();
    let experience = VirtualModule {
        specifier: "crucible:experience",
        path: "shared/crucible-experience.luau",
        source: "return { Products = { CoinPack = { key = \"coin-pack\", id = 1001 } } }\n",
    };
    let target = Target::Game { instances: &instances, include: &include, modules: &[experience] };
    let atlas = IconAtlas::from([("coins".into(), IconRect { asset: "1".into(), x: 2, y: 2 })]);
    let (compiled, info) = crucible_transform::compile_game(
        &repo().join("examples/sample-game/tsconfig.json"),
        target,
        IconMode::Build(Ok(atlas)),
    )
    .unwrap_or_else(|failure| panic!("the sample game compiles:\n{failure}"));
    assert_eq!(info.icons, ["coins"]);
    let modules = compiled.modules;
    let mut paths: Vec<&str> = modules.iter().map(|m| m.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "client/main.client.luau",
            "client/systems/hud.luau",
            "client/systems/menu.luau",
            "client/systems/renderer.hot.luau",
            "server/legacy.luau",
            "server/main.server.luau",
            "server/stats-import.luau",
            "server/systems/controller.luau",
            "server/systems/event.luau",
            "server/systems/member.luau",
            "server/systems/shop.luau",
            "server/systems/store.luau",
            "server/systems/wallet.luau",
            "shared/crucible-experience.luau",
            "shared/messages.luau",
            "shared/profile.luau",
            "shared/state.luau",
        ]
    );
    let source = |path: &str| &modules.iter().find(|m| m.path == path).unwrap().source;
    let runtime = "local TS = require(game:GetService(\"ReplicatedStorage\"):WaitForChild(\"rbxts_include\"):WaitForChild(\"RuntimeLib\"))";
    for module in modules.iter().filter(|m| m.path != experience.path) {
        assert!(module.source.contains(runtime), "{} requires the runtime library:\n{}", module.path, module.source);
    }
    assert!(
        source("server/main.server.luau").contains("load = { \"crucible-path:ServerScriptService/TS/systems/**\" },")
    );
    assert!(
        source("client/main.client.luau")
            .contains("load = { \"crucible-path:StarterPlayer/StarterPlayerScripts/TS/systems/**\" },")
    );
    let controller = source("server/systems/controller.luau");
    assert!(controller.contains(
        "__crucible.defineClass(Controller, {\n\tkind = \"subsystem\",\n\tid = \"@trioforge/crucible-sample-game/server/systems/controller:Controller\",\n\tname = \"Controller\",\n\tdeps = { \"@trioforge/crucible-sample-game/server/systems/store:Store\", \"@trioforge/crucible-sample-game/server/systems/store:StoreStatus\", \"@trioforge/crucible-sample-game/server/systems/store:Store\" },\n\tprovides = {},\n\tfieldStart = 1,\n})"
    ));
    assert!(controller.contains("self.status = __crucible.resolveField(0)"));
    assert!(controller.contains("self.storeField = __crucible.resolveField(1)"));
    let member = source("server/systems/member.luau");
    assert!(member.contains("self.speed = __crucible.attribute(self, \"speed\", 17)"));
    assert!(member.contains("\ttag = \"S2Member\",\n\tinstance = { \"Part\" },\n\tattributes = {"));
}
