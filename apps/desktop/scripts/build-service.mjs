// Builds crossdesk-service.exe and places it where Tauri expects a sidecar binary.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const desktopDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = join(desktopDir, "..", "..");

const hostTriple = () =>
    execFileSync("rustc", ["-vV"], { encoding: "utf8" })
        .split("\n")
        .find((line) => line.startsWith("host:"))
        ?.slice("host:".length)
        .trim();

const triple = process.env.TAURI_ENV_TARGET_TRIPLE ?? hostTriple();
if (!triple) throw new Error("Cannot tell which Rust target to build for.");

execFileSync(
    "cargo",
    ["build", "--release", "-p", "cdrp-platform", "--bin", "crossdesk-service", "--target", triple],
    { cwd: repoRoot, stdio: "inherit" },
);

const binaries = join(desktopDir, "src-tauri", "binaries");
mkdirSync(binaries, { recursive: true });
copyFileSync(
    join(repoRoot, "target", triple, "release", "crossdesk-service.exe"),
    join(binaries, `crossdesk-service-${triple}.exe`),
);
