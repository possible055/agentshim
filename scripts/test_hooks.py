import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def git_bash() -> str:
    if os.name != "nt":
        return "bash"
    git_shell = subprocess.check_output(["git", "var", "GIT_SHELL_PATH"], text=True).strip()
    return str(Path(git_shell).with_name("bash.exe"))


class HookOutputTests(unittest.TestCase):
    def test_sleep_gate_accepts_an_empty_diff(self) -> None:
        result = subprocess.run(
            [git_bash(), "scripts/check-test-sleeps.sh", "HEAD", "HEAD"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, "")

    def test_sleep_gate_requires_a_reason_for_new_fixed_waits(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            local_git_vars = subprocess.check_output(
                ["git", "rev-parse", "--local-env-vars"], text=True
            )
            env = {
                key: value
                for key, value in os.environ.items()
                if key not in local_git_vars.splitlines()
            }

            def git(*args: str) -> str:
                return subprocess.check_output(
                    ["git", *args], cwd=directory, text=True, env=env
                ).strip()

            git("init", "--quiet")
            base = git("write-tree")
            waits = {
                "tests/wait.rs": ("", "tokio::time::sleep(delay).await;\n", ""),
                "adapters/dsh/tests/fixed wait.spec.ts": ("", "setTimeout(resolve, delay);\n", ""),
                "src/retry.rs": (
                    "#[cfg(test)]\nmod tests {\n    #[test]\n    fn waits() {\n",
                    "        std::thread::sleep(std::time::Duration::ZERO);\n",
                    "    }\n}\n\npub fn retry() {\n"
                    "    std::thread::sleep(std::time::Duration::ZERO);\n}\n",
                ),
            }
            for marker in ("", "// sleep-allow: exercises a real timer\n"):
                for name, (before, wait, after) in waits.items():
                    path = directory / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    indent = wait[: len(wait) - len(wait.lstrip())]
                    allowed = indent + marker if marker else ""
                    path.write_text(before + allowed + wait + after, encoding="utf-8", newline="\n")
                git("-c", "core.autocrlf=false", "add", "--", *waits)
                result = subprocess.run(
                    [
                        git_bash(),
                        (ROOT / "scripts/check-test-sleeps.sh").as_posix(),
                        base,
                        git("write-tree"),
                    ],
                    cwd=directory,
                    capture_output=True,
                    text=True,
                    env=env,
                    check=False,
                )
                if marker:
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                else:
                    self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                    for name, (before, _, _) in waits.items():
                        line = before.count("\n") + 1
                        self.assertIn(f"{name}:{line}: new sleep", result.stdout)

    def test_success_is_silent_and_failure_preserves_output_and_status(self) -> None:
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            pre_commit = directory / "pre-commit"
            pre_commit.write_text("#!/bin/sh\nexit 99\n", encoding="utf-8", newline="\n")
            pre_commit.chmod(0o755)
            uv = directory / "uv"
            uv.write_text(
                "#!/bin/sh\nprintf 'stdout: %s\\n' \"$*\"\nprintf 'stderr message\\n' >&2\n"
                'exit "$HOOK_TEST_STATUS"\n',
                encoding="utf-8",
                newline="\n",
            )
            uv.chmod(0o755)
            bash = git_bash()
            for hook in ("pre-commit", "pre-push"):
                for status in (0, 17):
                    with self.subTest(hook=hook, status=status):
                        result = subprocess.run(
                            [
                                bash,
                                "-c",
                                'fixture=$(cd "$1" && pwd) && '
                                'export PATH="$fixture:$PATH" TMPDIR="$fixture" && '
                                'shift && exec "$BASH" "$@"',
                                "hook-test",
                                directory.as_posix(),
                                f"scripts/hooks/{hook}",
                                "origin",
                                "remote",
                            ],
                            cwd=ROOT,
                            input="",
                            capture_output=True,
                            text=True,
                            env=dict(os.environ, HOOK_TEST_STATUS=str(status)),
                            check=False,
                        )
                        self.assertEqual(result.returncode, status, result.stderr)
                        self.assertEqual(result.stdout, "")
                        if status:
                            self.assertIn("run --frozen --group dev -- pre-commit", result.stderr)
                            self.assertIn(f"--hook-type={hook}", result.stderr)
                            self.assertIn("-- origin remote", result.stderr)
                            self.assertIn("stderr message", result.stderr)
                        else:
                            self.assertEqual(result.stderr, "")
                        self.assertEqual(
                            sorted(path.name for path in directory.iterdir()), ["pre-commit", "uv"]
                        )


if __name__ == "__main__":
    unittest.main()
