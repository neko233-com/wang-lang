import hashlib
import json
import struct
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch
import zipfile
import AcceptanceController as A

SHA="a"*40;TREE="b"*40
TARGET="aarch64-apple-darwin"
AUTH=A.authority(SHA,TREE,123,2,TARGET,"c"*64,"d"*64)
REPO={"id":A.REPO_ID,"full_name":A.REPO,"private":False,"default_branch":"main"}
COMMIT={"sha":SHA,"tree":{"sha":TREE}}
RUN={"id":123,"run_attempt":2,"head_sha":SHA,"head_branch":"main","event":"workflow_dispatch",
     "path":A.WORKFLOW,"repository":REPO,"head_repository":REPO,"status":"in_progress"}

def job(id,name,status="completed",conclusion="success"):
    return {"id":id,"name":name,"run_id":123,"run_attempt":2,"head_sha":SHA,
            "status":status,"conclusion":conclusion}

def jobs():
    rows=[job(1,"freeze"),job(2,"wasm"),job(3,"package-"+TARGET),
          job(4,"package-x86_64-pc-windows-msvc","in_progress",None)]
    return {"total_count":len(rows),"jobs":rows}

def artifact(id,name):
    return {"id":id,"name":name,"expired":False,"size_in_bytes":100,
            "digest":"sha256:"+"f"*64,"workflow_run":{"id":123,"repository_id":A.REPO_ID,
            "head_repository_id":A.REPO_ID,"head_sha":SHA,"head_branch":"main"}}

def artifacts():
    rows=[artifact(i+1,n) for i,n in enumerate(A.names(AUTH).values())]
    rows.append(artifact(10,"package-x86_64-pc-windows-msvc-attempt-1"))
    return {"total_count":len(rows),"artifacts":rows}

class AcceptanceTests(unittest.TestCase):
    def test_independent_ready_while_another_target_running(self):
        q=A.inspect(AUTH,REPO,COMMIT,RUN,jobs(),artifacts())
        self.assertEqual(q["state"],"ready_custody_verification")
        body={k:v for k,v in q.items() if k not in ("state","probe_key")}
        self.assertEqual(q["probe_key"],A.key(body))
        self.assertEqual(set(q["artifacts"]),{"freeze","wasm","package","status"})
        self.assertNotIn("package-x86_64-pc-windows-msvc",q["jobs"])

    def test_wait_status_artifacts_and_failed_target(self):
        j=jobs();j["jobs"][2]["status"]="in_progress";j["jobs"][2]["conclusion"]=None
        self.assertEqual(A.inspect(AUTH,REPO,COMMIT,RUN,j,artifacts())["state"],"pending_job")
        j["jobs"][2]["status"]="completed";j["jobs"][2]["conclusion"]="failure"
        self.assertEqual(A.inspect(AUTH,REPO,COMMIT,RUN,j,artifacts())["state"],"blocked_job")
        x=artifacts();x["artifacts"].pop(2);x["total_count"]-=1
        self.assertEqual(A.inspect(AUTH,REPO,COMMIT,RUN,jobs(),x)["state"],"pending_artifact")

    def test_exact_source_attempt_workflow_artifact_refusals(self):
        for run in ({**RUN,"run_attempt":1},{**RUN,"head_sha":"e"*40},
                    {**RUN,"path":"other.yml"},{**RUN,"event":"push"}):
            with self.assertRaisesRegex(ValueError,"workflow run"):
                A.inspect(AUTH,REPO,COMMIT,run,jobs(),artifacts())
        with self.assertRaisesRegex(ValueError,"source tree"):
            A.inspect(AUTH,REPO,{**COMMIT,"tree":{"sha":"e"*40}},RUN,jobs(),artifacts())
        for field,value in (("expired",True),("digest",None),("workflow_run",{})):
            x=artifacts();x["artifacts"][2][field]=value
            with self.assertRaisesRegex(ValueError,"artifact source"):
                A.inspect(AUTH,REPO,COMMIT,RUN,jobs(),x)
        x=artifacts();x["artifacts"].append(artifact(11,A.names(AUTH)["package"]));x["total_count"]+=1
        with self.assertRaisesRegex(ValueError,"artifact source"):
            A.inspect(AUTH,REPO,COMMIT,RUN,jobs(),x)
        j=jobs();j["total_count"]+=1
        with self.assertRaisesRegex(ValueError,"truncated"):
            A.inspect(AUTH,REPO,COMMIT,RUN,j,artifacts())

    def test_bounded_owned_zip_extract_and_refusals(self):
        with tempfile.TemporaryDirectory(prefix="wang-111-acceptance-fixture-") as tmp:
            root=Path(tmp);archive=root/"fixture.zip"
            with zipfile.ZipFile(archive,"w") as z:z.writestr("row.json",b"{}\n")
            info=A.file_digest(archive,4096)
            self.assertEqual(A.unpack(archive,info,{"row.json":32},root/"out",32),3)
            self.assertEqual((root/"out"/"row.json").read_bytes(),b"{}\n")
            with self.assertRaisesRegex(ValueError,"digest"):
                A.unpack(archive,{**info,"sha256":"0"*64},{"row.json":32},root/"bad",32)
            with self.assertRaisesRegex(ValueError,"extent"):
                A.unpack(archive,info,{"row.json":32},root/"small",2)
            bad=root/"bad.zip"
            with zipfile.ZipFile(bad,"w") as z:z.writestr("../row.json",b"x")
            with self.assertRaisesRegex(ValueError,"unexpected"):
                A.unpack(bad,A.file_digest(bad,4096),{"row.json":32},root/"badpath",32)
            self.assertFalse((root/"badpath").exists())
        self.assertFalse(root.exists())

    def test_held_descriptor_path_substitution_refuses(self):
        with tempfile.TemporaryDirectory(prefix="wang-111-held-zip-") as tmp:
            root=Path(tmp);archive=root/"fixture.zip";moved=root/"held.zip"
            with zipfile.ZipFile(archive,"w") as z:z.writestr("row.json",b"original")
            info=A.file_digest(archive,4096);original=A.archive_members
            def substitute(z,expected,budget):
                archive.rename(moved)
                with zipfile.ZipFile(archive,"w") as other:other.writestr("row.json",b"replacement")
                return original(z,expected,budget)
            with patch.object(A,"archive_members",side_effect=substitute):
                with self.assertRaisesRegex(ValueError,"pathname replaced"):
                    A.unpack(archive,info,{"row.json":32},root/"out",32)
            # Bytes came only from the authenticated held descriptor.
            self.assertEqual((root/"out"/"row.json").read_bytes(),b"original")
        self.assertFalse(root.exists())

    def test_classic_zip_prebounds_nul_count_and_zip64(self):
        with tempfile.TemporaryDirectory(prefix="wang-111-classic-zip-") as tmp:
            root=Path(tmp);good=root/"good.zip"
            with zipfile.ZipFile(good,"w",compression=zipfile.ZIP_DEFLATED) as z:
                z.writestr("row.json",b"value")
                z.comment=b"ordinary comment"
            raw=good.read_bytes();cd=raw.index(b"PK\x01\x02");end=raw.rindex(b"PK\x05\x06")
            self.assertEqual(A.unpack(good,A.file_digest(good,4096),{"row.json":32},root/"good",32),5)
            variants=[]
            x=bytearray(raw);x[cd+46+3]=0;variants.append((x,"NUL"))
            x=bytearray(raw);struct.pack_into("<HH",x,end+8,2,2);variants.append((x,"entry count"))
            x=bytearray(raw);struct.pack_into("<L",x,end+12,A.MAX_CENTRAL+1);variants.append((x,"central directory extent"))
            x=bytearray(raw);struct.pack_into("<H",x,end+10,65535);variants.append((x,"ZIP64"))
            for i,(data,pattern) in enumerate(variants):
                bad=root/("bad"+str(i)+".zip");bad.write_bytes(data)
                dest=root/("badout"+str(i))
                with self.assertRaisesRegex(ValueError,pattern):
                    A.unpack(bad,A.file_digest(bad,4096),{"row.json":32},dest,32)
                self.assertFalse(dest.exists())
            z64=root/"zip64-local.zip"
            with zipfile.ZipFile(z64,"w") as z:
                with z.open("row.json","w",force_zip64=True) as fd:fd.write(b"x")
            with self.assertRaisesRegex(ValueError,"ZIP64"):
                A.unpack(z64,A.file_digest(z64,4096),{"row.json":32},root/"zip64out",32)
            self.assertFalse((root/"zip64out").exists())
            alias=zipfile.ZipInfo("row.json\0alias");alias.file_size=1
            class Rows:
                def infolist(self):return [alias]
            with self.assertRaisesRegex(ValueError,"unexpected ZIP member"):
                A.archive_members(Rows(),{"row.json":32},32)
        self.assertFalse(root.exists())

if __name__=="__main__":unittest.main()
