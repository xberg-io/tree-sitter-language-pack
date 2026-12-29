import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from lint_grammar_licenses import classify_license


class LicenseExpressionTests(unittest.TestCase):
    def test_conjunction_needs_every_part_permissive(self) -> None:
        assert classify_license("MIT AND BSD-3-Clause AND Artistic-1.0-Perl") == "permissive"
        assert classify_license("MIT AND GPL-2.0-only") == "copyleft"
        assert classify_license("MIT AND Proprietary") == "unknown"

    def test_choice_needs_one_permissive_alternative(self) -> None:
        assert classify_license("GPL-2.0-only OR MIT") == "permissive"

    def test_llvm_exception_stays_permissive(self) -> None:
        assert classify_license("Apache-2.0 WITH LLVM-exception AND MIT") == "permissive"
        assert classify_license("GPL-2.0-only WITH Classpath-exception-2.0") == "unknown"


if __name__ == "__main__":
    unittest.main()
