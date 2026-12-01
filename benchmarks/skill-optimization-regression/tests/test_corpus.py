"""Guard against lost shared C23 context or accidentally scoring sibling predicates."""
import json
from pathlib import Path
import re
import unittest

HERE = Path(__file__).resolve().parents[1]


class C23ContextTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = (HERE / 'private/sources/requests.md').read_text()
        cls.section = source.split('## C23\n', 1)[1].split('## C24\n', 1)[0]
        cls.predicates = re.findall(r'^[1-7]\. \*\*[^*]+\*\*.*$', cls.section, re.M)
        cls.suffix = cls.section.split(cls.predicates[-1], 1)[1]
        cls.suffix_clauses = [p.strip() for p in re.split(r'\n\s*\n', cls.suffix) if p.strip()]
        cls.oracles = json.loads((HERE / 'private/oracles.json').read_text())['cases']

    def test_all_prompts_have_exact_shared_suffix_and_one_predicate(self):
        self.assertEqual(len(self.predicates), 7)
        self.assertEqual(len(self.suffix_clauses), 3)
        for index, predicate in enumerate(self.predicates, 1):
            with self.subTest(case=index):
                prompt = (HERE / f'prompts/C23-{index:02}.md').read_text()
                self.assertTrue(prompt.endswith(self.suffix))
                self.assertEqual(prompt.count(self.suffix), 1)
                self.assertEqual(re.findall(r'^[1-7]\. \*\*[^*]+\*\*.*$', prompt, re.M), [predicate])

    def test_all_oracles_cover_suffix_and_selected_predicate_only(self):
        for index, predicate in enumerate(self.predicates, 1):
            with self.subTest(case=index):
                excerpts = [check['source_excerpt'] for check in self.oracles[f'C23-{index:02}']['checks']]
                for clause in self.suffix_clauses:
                    self.assertEqual(excerpts.count(clause), 1)
                self.assertEqual(excerpts.count(predicate), 1)
                for sibling in self.predicates:
                    if sibling != predicate:
                        self.assertNotIn(sibling, excerpts)


if __name__ == '__main__':
    unittest.main()
