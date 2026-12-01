"""Small validation probes; these do not evaluate a model or execute contracts."""
import copy
import importlib.util
from pathlib import Path
import unittest

HERE=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('suite_score',HERE/'score.py')
score=importlib.util.module_from_spec(spec)
spec.loader.exec_module(score)


class ScoreTests(unittest.TestCase):
    def setUp(self):
        self.manifest=score.load_manifest()
        self.case=self.manifest['cases'][0]

    def record(self):
        return {'case_id':self.case['id'],'status':'complete','reviewer':'fixture reviewer',
            'compiled':None,'compile_evidence':'','failure_categories':[],
            'checks':[{'id':c['id'],'observed':True,'evidence':'Synthetic schema probe; not evaluation evidence'} for c in self.case['oracle']['checks']]}

    def test_missing_results_never_pass(self):
        report=score.summarize([],self.manifest)
        self.assertEqual(report['task_review_pass_rate']['passed'],0)
        self.assertEqual(report['status_counts']['missing'],len(self.manifest['cases']))
        self.assertIsNone(report['compile_correctness']['rate'])

    def test_unknown_compilation_cannot_earn_build_verified_pass(self):
        report=score.summarize([self.record()],self.manifest)
        self.assertEqual(report['task_review_pass_rate']['passed'],1)
        self.assertEqual(report['build_verified_review_pass_rate']['passed'],0)

    def test_expected_compile_failure_is_compile_correctness(self):
        manifest=copy.deepcopy(self.manifest)
        manifest['cases'][0]['compile_expected']=False
        row=self.record()
        row.update(compiled=False,compile_evidence='synthetic failure log')
        report=score.summarize([row],manifest)
        self.assertEqual(report['compile_correctness'],{'passed':1,'total':1,'rate':1.0})
        self.assertEqual(report['build_verified_review_pass_rate']['passed'],0)

    def test_failure_category_schema(self):
        for categories in ['wrong_authorization',[1],[''],['Bad Category'],['duplicate','duplicate']]:
            with self.subTest(categories=categories):
                row=self.record()
                row['failure_categories']=categories
                with self.assertRaises(ValueError): score.summarize([row],self.manifest)

    def test_unsubstantiated_boolean_rejected(self):
        row=self.record()
        row['checks'][0]['evidence']=''
        with self.assertRaises(ValueError): score.summarize([row],self.manifest)

    def test_complete_review_must_cover_all_checks(self):
        row=self.record()
        row['checks'].pop()
        with self.assertRaises(ValueError): score.summarize([row],self.manifest)

    def test_duplicate_result_and_expected_override_rejected(self):
        row=self.record()
        with self.assertRaises(ValueError): score.summarize([row,row],self.manifest)
        row['checks'][0]['expected']=True
        with self.assertRaises(ValueError): score.summarize([row],self.manifest)

    def test_c23_partial_family_does_not_pass(self):
        case=next(c for c in self.manifest['cases'] if c['family']=='C23')
        row=self.record()
        row['case_id']=case['id']
        row['checks']=[{'id':c['id'],'observed':True,'evidence':'Synthetic schema probe'} for c in case['oracle']['checks']]
        report=score.summarize([row],self.manifest)
        self.assertEqual(report['task_review_pass_rate']['passed'],1)
        self.assertEqual(report['source_family_review_pass_rate']['passed'],0)


if __name__=='__main__': unittest.main()
