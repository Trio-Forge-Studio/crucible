import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const sample = path.resolve(import.meta.dirname, "../../examples/sample-game");
const { dependencies, devDependencies } = JSON.parse(fs.readFileSync(path.join(sample, "package.json"), "utf8"));
export function typecheck(files, options = {}) {
	const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "crucible-types-"));
	try {
		// A node_modules junction breaks the relative package symlinks pnpm creates on Windows.
		for (const name of Object.keys({ ...dependencies, ...devDependencies })) {
			const target = path.join(scratch, "node_modules", name);
			fs.mkdirSync(path.dirname(target), { recursive: true });
			fs.symlinkSync(fs.realpathSync(path.join(sample, "node_modules", name)), target, "junction");
		}
		fs.mkdirSync(path.join(scratch, "src"));
		for (const side of ["shared", "server", "client"])
			fs.symlinkSync(path.join(sample, "src", side), path.join(scratch, "src", side), "junction");
		// crucible build generates it, and the sample's shop imports the module it declares.
		fs.copyFileSync(
			path.join(sample, "src/crucible-experience.d.ts"),
			path.join(scratch, "src/crucible-experience.d.ts"),
		);
		const names = [];
		for (const [name, code] of files) {
			const file = path.join(scratch, "src", path.relative(path.join(sample, "src"), name));
			fs.mkdirSync(path.dirname(file), { recursive: true });
			fs.writeFileSync(file, code);
			names.push(file);
		}
		fs.writeFileSync(
			path.join(scratch, "tsconfig.json"),
			JSON.stringify({
				extends: path.join(sample, "tsconfig.json"),
				compilerOptions: { noEmit: true, rootDir: scratch, ...options },
				files: [...names, path.join(scratch, "src/crucible-experience.d.ts")],
				include: [],
			}),
		);
		const result = spawnSync(
			process.execPath,
			[
				path.join(path.dirname(require.resolve("tsrs/package.json")), "bin/tsrs"),
				"-p",
				path.join(scratch, "tsconfig.json"),
				"--pretty",
				"false",
			],
			{ encoding: "utf8" },
		);
		if (result.error) throw result.error;
		return { status: result.status, output: result.stdout + result.stderr };
	} finally {
		fs.rmSync(scratch, { recursive: true, force: true });
	}
}
