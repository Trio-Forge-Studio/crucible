import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { cliVersion, PLATFORMS, stage } from "./stage.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const [binaryDirectory, outputDirectory, notices] = process.argv.slice(2);
assert.ok(
	binaryDirectory && outputDirectory && notices,
	"Usage: node crates/cli/npm/release.mjs <binaries> <out> <notices>",
);
const release = cliVersion();
if (process.env.GITHUB_EVENT_NAME === "push") {
	assert.equal(process.env.GITHUB_REF, `refs/tags/v${release}`, "release tag must match Cargo.toml");
}
// npm refuses even a dry-run publish of a released version, and the Cargo version stays released until the next bump.
let version = release;
if (process.env.GITHUB_EVENT_NAME === "workflow_dispatch") {
	assert.ok(process.env.GITHUB_RUN_ID, "manual release staging needs GITHUB_RUN_ID");
	version = `${release}-dispatch.${process.env.GITHUB_RUN_ID}`;
}
for (const required of ["rojo ", "tsrs NOTICE", "roblox-ts 3.0.0 runtime library", "Copyright (c) 2019 Eryn L. K."]) {
	assert.ok(readFileSync(notices, "utf8").includes(required), `generated notices must include ${required.trim()}`);
}
const output = resolve(outputDirectory);
const packages = stage(
	join(output, "packages"),
	Object.fromEntries(
		PLATFORMS.map(({ os, cpu }) => [
			`${os}-${cpu}`,
			resolve(binaryDirectory, `${os}-${cpu}`, os === "win32" ? "crucible.exe" : "crucible"),
		]),
	),
	resolve(notices),
	version,
);
// The compiler types keep roblox-ts's license, because they are a copy of its compiler types.
for (const [folder, license] of [
	["crucible", join(root, "LICENSE")],
	["compiler-types", join(root, "packages", "compiler-types", "LICENSE")],
]) {
	const staged = join(output, "packages", folder === "crucible" ? "runtime" : folder);
	mkdirSync(staged);
	const source = join(root, "packages", folder);
	const manifest = JSON.parse(readFileSync(join(source, "package.json"), "utf8"));
	assert.equal(manifest.private, undefined);
	assert.equal(manifest.version, release, `${manifest.name} and CLI versions must match`);
	manifest.version = version;
	delete manifest.scripts;
	delete manifest.devDependencies;
	for (const entry of manifest.files) {
		if (entry !== "LICENSE") cpSync(join(source, entry), join(staged, entry), { recursive: true });
	}
	copyFileSync(license, join(staged, "LICENSE"));
	writeFileSync(join(staged, "package.json"), `${JSON.stringify(manifest, null, "\t")}\n`);
	packages.push(staged);
}
const tarballs = join(output, "tarballs");
rmSync(tarballs, { recursive: true, force: true });
mkdirSync(tarballs, { recursive: true });
for (const directory of packages) {
	const pkg = JSON.parse(readFileSync(join(directory, "package.json"), "utf8"));
	assert.equal(pkg.version, version);
	assert.equal(pkg.license, "MIT");
	assert.equal(pkg.private, undefined);
	const packed = spawnSync("npm", ["pack", "--dry-run", "--json"], {
		cwd: directory,
		encoding: "utf8",
		shell: process.platform === "win32",
	});
	assert.equal(packed.status, 0, packed.stderr);
	const files = JSON.parse(packed.stdout)[0].files.map(({ path }) => path);
	assert.ok(files.includes("LICENSE"), `${pkg.name} must ship LICENSE`);
	assert.ok(
		files.every((file) => !file.endsWith(".tsbuildinfo") && !file.endsWith(".tgz")),
		`${pkg.name} must exclude build receipts and tarballs`,
	);
	if (pkg.name === "@trioforge/crucible") {
		for (const required of [
			"out/init.luau",
			"out/index.d.ts",
			"out/emit/init.luau",
			"out/server/init.luau",
			"out/client/init.luau",
			"out/testing/init.luau",
		]) {
			assert.ok(files.includes(required), `runtime must pack ${required}`);
		}
	} else if (pkg.name === "@trioforge/compiler-types") {
		for (const required of ["types/core.d.ts", "types/Iterable.d.ts"]) {
			assert.ok(files.includes(required), `compiler types must pack ${required}`);
		}
	} else if (pkg.os) {
		assert.ok(files.includes("THIRD_PARTY_NOTICES"), `${pkg.name} must ship notices`);
	}
	process.stdout.write(`${pkg.name}@${pkg.version}\n${files.join("\n")}\n`);
	const result = spawnSync("npm", ["pack", "--pack-destination", tarballs], {
		cwd: directory,
		stdio: "inherit",
		shell: process.platform === "win32",
	});
	assert.equal(result.status, 0, `pack ${pkg.name}`);
}
