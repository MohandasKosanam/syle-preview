import { execFileSync, spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const dir = dirname(fileURLToPath(import.meta.url));
const root = join(dir, "..");
const target = resolve(process.env.SYLE_BROWSER_TARGET_DIR ?? join(root, "browser", "target"));
const cargo = process.env.SYLE_BROWSER_CARGO ?? "cargo";
const rustcName = process.platform === "win32" ? "rustc.exe" : "rustc";
const rustc = process.env.RUSTC ?? (isAbsolute(cargo) ? join(dirname(cargo), rustcName) : rustcName);
const sysroot = execFileSync(rustc, ["--print", "sysroot"], { encoding: "utf8", windowsHide: true }).trim();
const separator = "\x1f";
const inherited = process.env.CARGO_ENCODED_RUSTFLAGS?.split(separator)
  ?? (process.env.RUSTFLAGS ?? "").split(/\s+/);
const prefixes = [[homedir(), "/build-home"], [root, "/syle-source"], [sysroot, "/rust-toolchain"]];
const remap = prefixes.flatMap(([from, to]) =>
  [...new Set([from, from.replaceAll("\\", "/")])].map((prefix) => "--remap-path-prefix=" + prefix + "=" + to));
const flags = [...inherited, ...remap].filter(Boolean).join(separator);
const run = (command, args, extraEnv = {}) => {
  const result = spawnSync(command, args, {
    cwd: root, env: { ...process.env, ...extraEnv }, stdio: "inherit", windowsHide: true,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
};
run(cargo, [
  "build", "--manifest-path", "browser/Cargo.toml", "--lib", "--target", "wasm32-unknown-unknown",
  "--release", "--locked", "--offline",
], { CARGO_TARGET_DIR: target, CARGO_ENCODED_RUSTFLAGS: flags });
const wasm = join(target, "wasm32-unknown-unknown", "release", "syle_browser.wasm");
run(process.execPath, [join(dir, "build.mjs")], { SYLE_BROWSER_WASM_PATH: wasm });
