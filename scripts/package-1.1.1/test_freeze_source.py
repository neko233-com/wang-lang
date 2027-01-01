import copy
import hashlib
import json
import os
import unittest
from unittest.mock import patch
import Freeze
import SourceGate
import SourceProof

COMMIT="a"*40
TREE="b"*40
HELPER="c"*64
TARGETS=["aarch64-apple-darwin"]

def sample():
    provider="crates/wang-aot/build.rs"
    static={path:{"sha256":HELPER if path==SourceGate.SCRIPT else "d"*64}
            for path in Freeze.STATIC}
    providers={provider:{"sha256":"e"*64}}
    body={"format":"wang-desktop-source-proof/1","version":"1.1.1",
          "scope":"immutable_git_objects_only","source_commit":COMMIT,
          "source_tree":TREE,"selected_targets":TARGETS,
          "provider_closure":{"tree":"f"*40,"count":1,"git_map_sha256":"1"*64},
          "static":static,"providers":providers,"hashed_unique_bytes":1}
    return sign(body), {k:{"bytes":1,"sha256":"2"*64} for k in set(static)|set(providers)}

def sign(body):
    body={k:v for k,v in body.items() if k!="source_proof_key"}
    key=hashlib.sha256((json.dumps(body,sort_keys=True,separators=(",",":"))+"\n").encode()).hexdigest()
    return {**body,"source_proof_key":key}

class FreezeSourceTests(unittest.TestCase):
    def test_exact_versioned_static_and_unapproved_policy(self):
        self.assertEqual(set(Freeze.STATIC),set(SourceProof.STATIC))
        self.assertEqual(Freeze.VERSION,SourceProof.VERSION)
        self.assertEqual(set(Freeze.ROWS),set(SourceProof.TARGETS))
        self.assertIn(SourceGate.SCRIPT,Freeze.STATIC)
        self.assertIn(Freeze.SOURCE_GATE,Freeze.STATIC)
        policy={"format":"wang-desktop-package-policy/1","version":"1.1.1","approved":False,
                "rust":{},"sdk_scope":"required-windows-x64-embed-if-selected",
                "targets":{},"provider_closure":None,"approved_targets":[]}
        with patch.object(Freeze,"read",return_value=policy):
            with self.assertRaisesRegex(RuntimeError,"unapproved package policy"):
                Freeze.policy(TARGETS)

    def test_bind_rejects_wrong_pin_closure_static_and_files(self):
        p,files=sample()
        policy={"provider_closure":p["provider_closure"]}
        with patch.object(Freeze,"source_gate",return_value={"bind":SourceGate.bind}),patch.dict(os.environ,{"WANG_SOURCE_PROOF_SHA256":HELPER},clear=True):
            Freeze.bind_source(p,COMMIT,TREE,TARGETS,policy,files)
            with self.assertRaisesRegex(RuntimeError,"closure"):
                Freeze.bind_source(p,COMMIT,TREE,TARGETS,{"provider_closure":{}},files)
            bad=copy.deepcopy(p);del bad["static"][Freeze.SOURCE_GATE]
            with self.assertRaisesRegex(RuntimeError,"closure"):
                Freeze.bind_source(sign(bad),COMMIT,TREE,TARGETS,policy,files)
            with self.assertRaisesRegex(RuntimeError,"closure"):
                Freeze.bind_source(p,COMMIT,TREE,TARGETS,policy,{})
            with patch.dict(os.environ,{"WANG_SOURCE_PROOF_SHA256":"3"*64},clear=True):
                with self.assertRaisesRegex(ValueError,"reviewed bytes"):
                    Freeze.bind_source(p,COMMIT,TREE,TARGETS,policy,files)

    def test_check_freeze_binds_actual_run_and_proof_scope(self):
        p,files=sample()
        policy={"provider_closure":p["provider_closure"]}
        record={"format":"wang-desktop-package-freeze/1","version":"1.1.1",
                "source_commit":COMMIT,"source_tree":TREE,"workflow_commit":COMMIT,
                "run_id":"123","run_attempt":1,"policy":policy,"files":files,
                "selected_targets":TARGETS,"source_proof":p}
        env={"WANG_SOURCE_PROOF_SHA256":HELPER,"GITHUB_RUN_ID":"123","GITHUB_RUN_ATTEMPT":"1"}
        with patch.object(Freeze,"source_gate",return_value={"bind":SourceGate.bind}),patch.object(Freeze,"identity"),patch.object(Freeze,"policy",return_value=policy),patch.object(Freeze,"exact_inputs",return_value=files),patch.dict(os.environ,env,clear=True):
            with patch.object(Freeze,"read",return_value=record):
                self.assertIs(Freeze.check_freeze(None),record)
            for key,value,pattern in (("run_attempt",2,"run mismatch"),
                                      ("source_proof",sign({**p,"scope":"actual_package"}),"identity mismatch")):
                with patch.object(Freeze,"read",return_value={**record,key:value}):
                    with self.assertRaisesRegex((RuntimeError,ValueError),pattern):
                        Freeze.check_freeze(None)
            missing=dict(record);del missing["source_proof"]
            with patch.object(Freeze,"read",return_value=missing):
                with self.assertRaisesRegex(RuntimeError,"freeze schema"):
                    Freeze.check_freeze(None)
if __name__=="__main__": unittest.main()
