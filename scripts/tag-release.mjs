import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const cwd = new URL("../", import.meta.url);
const git = (...args) => execFileSync("git", args, { cwd, stdio: "inherit" });
const query = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" }).trimEnd();
const status = () => query("status", "--porcelain=v1", "--untracked-files=normal");

function release() {
  const args = process.argv.slice(2);
  const message = args[0]?.trim();
  if (args.length > 1 || (args.length && !message)) {
    throw new Error('Usage: npm run release [-- "commit message"]');
  }
  if (query("branch", "--show-current") !== "main") throw new Error("Release from main only.");
  const changes = status();
  if (changes && changes.split("\n").some((line) => line[1] !== " ")) {
    throw new Error("Resolve unstaged changes and untracked files before releasing.");
  }
  if (changes && !message) throw new Error('Staged changes require npm run release -- "commit message".');
  if (!changes && message) throw new Error("Nothing staged. Run npm run release to tag the current commit.");

  const { version } = JSON.parse(readFileSync(new URL("package.json", cwd), "utf8"));
  const tag = `v${version}`;
  execFileSync(process.execPath, ["scripts/check-version.mjs", tag], { cwd, stdio: "inherit" });
  git("diff", "--cached", "--check");
  if (query("tag", "--list", tag)) throw new Error(`Tag ${tag} already exists locally. Check it before retrying.`);

  if (changes) {
    git("commit", "-S", "-m", message);
    if (status()) throw new Error("Working tree changed during commit. Review it before tagging.");
  }
  git("tag", "-s", tag, "-m", `GVMP Launcher ${version}`, "HEAD");
  const push = ["push", "--atomic", "origin", "refs/heads/main", `refs/tags/${tag}`];
  try {
    git(...push);
  } catch {
    throw new Error(`Local tag ${tag} retained. Check the remote, then retry only: git ${push.join(" ")}`);
  }
}

try {
  release();
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
