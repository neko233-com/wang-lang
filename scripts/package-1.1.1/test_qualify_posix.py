import hashlib
import io
import json
import os
import platform
import signal
from pathlib import Path
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import QualifyPosix as Q

TARGET="aarch64-apple-darwin";COMMIT="a"*40;TREE="b"*40
PAYLOAD={"wang":{"bytes":4,"sha256":Q.sha(b"test")},"libwang_host.dylib":{"bytes":3,"sha256":Q.sha(b"lib")}}

def custody():
    archive={"name":"wang-1.1.1-"+TARGET+".tar.gz","bytes":12,"sha256":"e"*64}
    a={"source_commit":COMMIT,"source_tree":TREE,"target":TARGET,"run_id":123,"run_attempt":1}
    r={"format":"wang-desktop-package/1","version":"1.1.1","target":TARGET,"source_commit":COMMIT,"source_tree":TREE,
       "run_id":"123","run_attempt":1,"freeze_sha256":"d"*64,"cwang":"0","build_exit":0,"package_exit":0,
       "functional_validation":"not_run_in_packaging","installed_validation":"not_run_in_packaging",
       "archive":archive,"payload":PAYLOAD}
    h={"format":"wang-desktop-package-target-handoff/1","version":"1.1.1","target":TARGET,
       "source_commit":COMMIT,"source_tree":TREE,"run_id":"123","run_attempt":1,"freeze_sha256":"d"*64,
       "package_state":"package_custody_verified","functional_validation":"separate_receipt_required",
       "installed_validation":"separate_receipt_required","package_receipt":r,
       "assets":{archive["name"]:{k:archive[k] for k in ("bytes","sha256")}}}
    c={"format":"wang-111-detached-target-custody/1","scope":"package_custody_only",
       "authority":a,"source_proof_key":"f"*64,"handoff_key":Q.key(h),"handoff":h,
       "qualification":"separate_actual_receipt_required"}
    return {**c,"custody_key":Q.key(c)}

def plan(c):
    fixture=b"// synthetic fixture bytes only\n"
    blob=hashlib.sha1(("blob "+str(len(fixture))+"\0").encode()+fixture).hexdigest()
    p={"format":"wang-111-posix-qualification-plan/1","version":"1.1.1","source_commit":COMMIT,
       "source_tree":TREE,"target":TARGET,"custody_key":c["custody_key"],"qualifier_sha256":"d"*64,"toolchain":"in-tree-macho-experimental","native_test_boundary":"disposable_orchestrator_required",
       "cases":[{"id":"One","name":"One.test.wang","git":blob,"sha256":Q.sha(fixture),
                 "bytes":len(fixture),"modes":["source","wbc","native"],"tests":1}]}
    return p,fixture

class QualifyTests(unittest.TestCase):
    def test_custody_and_nonempty_external_plan(self):
        c=custody();Q.validate_custody(c,c["custody_key"],TARGET)
        with self.assertRaisesRegex(ValueError,"trusted custody"):
            Q.validate_custody(c,"0"*64,TARGET)
        with self.assertRaisesRegex(ValueError,"target/source"):
            Q.validate_custody(c,c["custody_key"],"x86_64-unknown-linux-musl")
        p,fixture=plan(c);raw=Q.canonical(p)
        self.assertEqual(Q.validate_plan(raw,Q.sha(raw),c,TARGET),p)
        with self.assertRaisesRegex(ValueError,"disposable orchestration"):
            Q.permit_native(p,False)
        self.assertEqual(Q.permit_native(p,True),"separate_actual_disposable_orchestrator_receipt_required")
        nonnested={**p,"cases":[{**p["cases"][0],"modes":["source"]}],"native_test_boundary":"not_selected"}
        data=Q.canonical(nonnested);self.assertEqual(Q.validate_plan(data,Q.sha(data),c,TARGET),nonnested)
        self.assertEqual(Q.permit_native(nonnested,False),"not_selected")
        with self.assertRaisesRegex(ValueError,"disposable orchestration"):
            Q.permit_native(nonnested,True)
        for change,pattern in (({"cases":[]},"nonempty"),({"toolchain":"host-toolchain"},"stock target"),
                               ({"source_tree":"0"*40},"source/target"),({"qualifier_sha256":"invalid"},"source/target"),({"native_test_boundary":"not_selected"},"boundary declaration")):
            x=Q.canonical({**p,**change})
            with self.assertRaisesRegex(ValueError,pattern):Q.validate_plan(x,Q.sha(x),c,TARGET)
        with tempfile.TemporaryDirectory(prefix="wang-111-plan-fixture-") as tmp:
            path=Path(tmp)/"One.test.wang";path.write_bytes(fixture)
            self.assertEqual(Q.fixture_bytes(path,p["cases"][0]),fixture)
            path.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError,"fixture bytes"):Q.fixture_bytes(path,p["cases"][0])
        self.assertFalse(Path(tmp).exists())
        self.assertEqual((len(Q.HELLO),Q.sha(Q.HELLO)),(158,Q.HELLO_SHA))

    def test_positive_counts_and_zero_refusal(self):
        Q.test_count("source",b"result: 1 passed, 0 skipped, 0 failed, 1 total\n",1)
        Q.test_count("wbc",b'WBC test result: {"failed":0,"files":1,"passed":1,"skipped":0,"total":1,"unsupported":0}\n',1)
        Q.test_count("native",b"native: 1 passed, 0 failed, 0 unsupported, 1 file(s)\n",1)
        for mode,out in (("source",b"result: 0 passed, 0 skipped, 0 failed, 0 total\n"),
                         ("wbc",b'WBC test result: {"failed":0,"files":1,"passed":0,"skipped":1,"total":1,"unsupported":1}\n'),
                         ("native",b"native: 0 passed, 0 failed, 1 unsupported, 1 file(s)\n")):
            with self.assertRaisesRegex(ValueError,"count/refusal"):Q.test_count(mode,out,1)

    def test_tiny_owned_tar_byte_custody_not_executable(self):
        with tempfile.TemporaryDirectory(prefix="wang-111-tar-byte-fixture-") as tmp:
            root=Path(tmp);archive=root/"fixture.tar.gz"
            with tarfile.open(archive,"w:gz") as t:
                for name,raw in (("wang",b"test"),("libwang_host.dylib",b"lib")):
                    row=tarfile.TarInfo(name);row.size=len(raw);t.addfile(row,io.BytesIO(raw))
            raw=archive.read_bytes();expected={"bytes":len(raw),"sha256":Q.sha(raw)}
            Q.extract_target(archive,expected,PAYLOAD,root/"out")
            self.assertEqual((root/"out"/"wang").read_bytes(),b"test")
            with self.assertRaisesRegex(ValueError,"archive identity"):
                Q.extract_target(archive,{**expected,"sha256":"0"*64},PAYLOAD,root/"bad")
            self.assertFalse((root/"bad").exists())
        self.assertFalse(root.exists())

    def test_owned_local_process_deadline(self):
        with tempfile.TemporaryDirectory(prefix="wang-111-process-fixture-") as tmp:
            root=Path(tmp);env=Q.env_owned(root);records=[]
            self.assertEqual(Q.command("synthetic",[sys.executable,"-I","-B","-c","print('ok')"],root,env,5,records),b"ok\n")
            with self.assertRaisesRegex(ValueError,"deadline"):
                Q.command("synthetic_timeout",[sys.executable,"-I","-B","-c","import time; time.sleep(2)"],root,env,0.1,records)
            self.assertEqual(records[0]["capture"],"complete")
            self.assertEqual(records[0]["expected_exit"],0)
            self.assertEqual(records[1]["timeout_ms"],100)
            self.assertEqual(records[1]["capture"],"bounded_prefix")
            self.assertLess(records[1]["exit"],0)
            self.assertTrue(all(x["leader_reaped"] for x in records))
            self.assertTrue(all(x["same_group_retirement"] in ("sigkill_sent_before_leader_reap","group_absent_before_leader_reap","sigkill_sent_to_live_anchor_before_reap") for x in records))
        self.assertFalse(root.exists())

    def test_normal_leader_closed_pipes_retires_same_group(self):
        import time
        with tempfile.TemporaryDirectory(prefix="wang-111-leader-close-fixture-") as tmp:
            root=Path(tmp);env=Q.env_owned(root);records=[];marker=root/"late-marker"
            child="import time,pathlib,sys; time.sleep(0.5); pathlib.Path(sys.argv[1]).write_text('late')"
            parent="import subprocess,sys; subprocess.Popen([sys.executable,'-I','-B','-c',sys.argv[1],sys.argv[2]],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL); print('done')"
            out=Q.command("leader_closed_pipes",[sys.executable,"-I","-B","-c",parent,child,str(marker)],root,env,5,records)
            self.assertEqual(out,b"done\n")
            self.assertEqual(records[0]["exit"],0)
            self.assertTrue(records[0]["leader_reaped"])
            self.assertEqual(records[0]["same_group_retirement"],"sigkill_sent_to_live_anchor_before_reap" if platform.system()=="Darwin" else "sigkill_sent_before_leader_reap")
            time.sleep(0.7)
            self.assertFalse(marker.exists())
        self.assertFalse(root.exists())

    def test_denied_group_never_retried_and_only_dead_leader_reaped(self):
        class Child:
            pid=123
            def __init__(self):self.waits=[]
            def wait(self,timeout):self.waits.append(timeout);return 0
        signals=[]
        def denied(pid,sig):
            signals.append((pid,sig));raise PermissionError("synthetic denial")
        dead=Child();group,reaped,error=Q.retire_group(dead,object(),denied)
        self.assertEqual(group,"not_proven");self.assertTrue(reaped)
        self.assertIn("PermissionError",error);self.assertEqual(dead.waits,[5])
        alive=Child();group,reaped,error=Q.retire_group(alive,None,denied)
        self.assertEqual(group,"not_proven");self.assertFalse(reaped)
        self.assertIn("PermissionError",error);self.assertEqual(alive.waits,[])
        self.assertEqual(len(signals),2)  # one exact attempt per synthetic child

    def test_mac_anchor_exact_order_and_denied_group_failure_mock_only(self):
        events=[]
        class Pipe:
            closed=False
            def close(self):self.closed=True;events.append("anchor_pipe_close")
        class Child:
            def __init__(self,pid,kind,status):
                self.pid=pid;self.kind=kind;self.status=status;self.stdin=Pipe()
            def wait(self,timeout):events.append((self.kind,"wait",timeout));return self.status
            def kill(self):events.append((self.kind,"direct_kill"))
        def assemble(anchor_status):
            anchor=Q.MacGroupAnchor.__new__(Q.MacGroupAnchor)
            anchor.proc=Child(123,"anchor",anchor_status)
            return anchor,Child(124,"child",0)
        def observed(proc):
            events.append((proc.kind,"observe"))
            return None
        def pgid(pid):
            events.append(("pgid",pid))
            return 123
        def kill(pid,sig):
            events.append(("killpg",pid,sig))
        anchor,child=assemble(-signal.SIGKILL)
        with patch.object(Q,"observe",side_effect=observed),patch.object(Q.os,"getpgid",side_effect=pgid),patch.object(Q.os,"killpg",side_effect=kill):
            group,ar,cr,error=anchor.retire_child(child)
        self.assertEqual((group,ar,cr,error),("sigkill_sent_to_live_anchor_before_reap",True,True,""))
        signal_at=events.index(("killpg",123,signal.SIGKILL))
        self.assertLess(signal_at,events.index("anchor_pipe_close"))
        self.assertLess(signal_at,events.index(("anchor","wait",5)))
        self.assertLess(signal_at,events.index(("child","wait",5)))
        self.assertNotIn(("child","direct_kill"),events)
        events.clear()
        def deny(pid,sig):
            events.append(("killpg",pid,sig));raise PermissionError("synthetic denial")
        anchor,child=assemble(0)
        with patch.object(Q,"observe",side_effect=observed),patch.object(Q.os,"getpgid",side_effect=pgid),patch.object(Q.os,"killpg",side_effect=deny):
            group,ar,cr,error=anchor.retire_child(child)
        self.assertEqual((group,ar,cr),("not_proven",True,True))
        self.assertIn("PermissionError",error)
        self.assertEqual(events.count(("killpg",123,signal.SIGKILL)),1)
        self.assertIn(("child","direct_kill"),events)
        self.assertLess(events.index("anchor_pipe_close"),events.index(("anchor","wait",5)))

if __name__=="__main__":unittest.main()
