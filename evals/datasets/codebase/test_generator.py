import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from evals.datasets.codebase.generator import (
    generate_codebase,
    has_complete_codebase,
    load_expected,
)


class GenerateCodebaseTest(unittest.TestCase):
    def test_preserves_unrelated_output(self) -> None:
        with TemporaryDirectory() as temp_dir:
            target = Path(temp_dir) / "dataset"
            target.mkdir()
            original = target / "notes.txt"
            original.write_text("keep these notes", encoding="utf-8")

            with self.assertRaisesRegex(FileExistsError, "already contains files"):
                generate_codebase(target, 1)
            with self.assertRaisesRegex(FileExistsError, "Missing or invalid dataset metadata"):
                has_complete_codebase(target, 1)
            self.assertEqual(original.read_text(encoding="utf-8"), "keep these notes")

    def test_rebuild_requires_permission_and_preserves_unrelated_files(self) -> None:
        with TemporaryDirectory() as temp_dir:
            target = Path(temp_dir) / "dataset"
            generate_codebase(target, 2)
            self.assertTrue(has_complete_codebase(target, 2))
            metadata = load_expected(target)
            source = target / metadata["read"]["path"]
            original = source.read_bytes()

            with self.assertRaisesRegex(FileExistsError, "--rebuild"):
                generate_codebase(target, 1)

            source.write_bytes(b"keep this replacement file")
            with self.assertRaisesRegex(FileExistsError, "file_000000"):
                generate_codebase(target, 2, rebuild=True)
            self.assertEqual(source.read_bytes(), b"keep this replacement file")

            source.unlink()
            with self.assertRaisesRegex(FileExistsError, "Incomplete or mismatched dataset"):
                has_complete_codebase(target, 2)
            generate_codebase(target, 2, rebuild=True)
            self.assertEqual(load_expected(target), metadata)
            self.assertEqual(source.read_bytes(), original)
