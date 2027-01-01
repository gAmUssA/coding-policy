"""Boundary tests for the installed command, with real Git and synthetic providers."""

import contextlib
import importlib
import io
import json
import os
import select
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
team = importlib.import_module("team")

WATCHDOG_SECONDS = 10

CONFIG = """
import json,sys,os
from pathlib import Path
def send(obj):print(json.dumps(obj))
args=sys.argv[1:-1]
review_confidence='PLAUSIBLE'
assert sys.argv[-1]=='--standalone'
assert 'OPENAI_API_KEY' not in os.environ and 'OPENCODE_API_KEY' not in os.environ
assert Path.cwd()==Path.home()
path=Path('.config/opencode/opencode.json')
cfg=json.loads(path.read_text())
model=cfg['model']
provider,name=model.split('/')
assert cfg['enabled_providers']==[provider] and cfg['small_model']==model
assert ('XDG_DATA_HOME' in os.environ)==(provider=='opencode-go')
if provider=='omlx':
    route=cfg['provider']['omlx']
    assert route['options']=={'baseURL':'http://127.0.0.1:18000/v1'}
    if name.startswith('Inkling'):
        assert route['models'][name]['options']=={'reasoning_effort':'medium'}
if args==['debug','config']:
    info={'policies':[{'action':'provider.use','resource':'*','effect':'deny'},
                      {'action':'provider.use','resource':provider,'effect':'allow'}]+cfg['policies'],
          'model':{'providerID':provider,'model':name},'permissions':cfg['permissions']}
    send([{'type':'document','path':str(path.resolve()),'info':info}])
elif args==['auth','list','--format','json']:
    send([{'id':'opencode','connections':[{'method':'oauth'}]}])
elif args==['api','GET','/api/experimental/usage/limits']:
    send({'data':{'go':{k:{'limited':False,'percent':30} for k in ('monthly','weekly','rolling')}}})
elif args==['models']:
    print(model)
else:
    assert args==['run','--format','json','--model',model]
    msg=sys.stdin.read()
    assert '@' not in msg and 'private-file' not in msg
    with Path(__file__).with_name("calls").open("a") as log:
        print(msg.split(" ",1)[0], file=log)
    data=json.loads(msg.split(chr(10),1)[1])
    assert data['files']=={'value.py':'value = 1\\n'}
    if msg.startswith('Propose'):
        answer={'edits':[{'path':'value.py','old':'value = 1','new':'value = 2'}]}
        if 'untrusted_notes' in data:
            assert 'verification' in msg.split(chr(10),1)[0]
            expected={'explorer':{'confidence':'CONFIRMED','note':'trace','check':'read value'}}
            if review_confidence!='REFUTED':
                expected['reviewer']={'confidence':'PLAUSIBLE','note':'tests','check':'read value'}
            assert data['untrusted_notes']==expected
            answer['verification']={'path':'value.py','case':'read value','expected':'2'}
        else:
            assert provider=='omlx' and 'verification' not in msg
        text=json.dumps(answer)
    else:
        assert provider=='omlx'
        explorer=msg.startswith('Trace')
        text=json.dumps({'confidence':'CONFIRMED' if explorer else review_confidence,
                         'note':'trace' if explorer else 'tests','check':'read value'})
    send({'type':'text','part':{'text':text}})
    send({'type':'step_finish','part':{'reason':'stop','cost':0}})
"""


class Workflow(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.enterContext(contextlib.chdir(self.root))
        self.cli = self.root / "opencode"
        self.cli.write_text("#!" + sys.executable + "\n" + CONFIG)
        self.cli.chmod(0o700)
        self.enterContext(
            patch.dict(
                os.environ,
                {
                    "PATH": str(self.root) + os.pathsep + os.environ["PATH"],
                    "HOME": str(self.root),
                    "REX_TEAM_TASK": "",
                    "OPENAI_API_KEY": "sentinel",
                    "OPENCODE_API_KEY": "sentinel",
                    "XDG_DATA_HOME": str(self.root / "storage"),
                },
            )
        )
        self.git("init", "-q")
        Path("value.py").write_text("value = 1\n")
        Path("other.py").write_text("private-file\n")
        self.git("add", "value.py", "other.py")
        self.http = self.enterContext(patch("http.client.HTTPConnection"))
        self.response = self.http.return_value.getresponse.return_value
        self.response.status = 200
        self.response.read.return_value = b'{"data":[{"id":"Inkling-2-Mini-oQ4e-mtp"},{"id":"Qwen4-35B-A3B-oQ4e-mtp"}]}'

    def git(self, *args, stdin=None):
        subprocess.run(
            ["git", *args], check=True, input=stdin, text=True, capture_output=True
        )

    def call(self, *args, task="Set value to 2 @other.py", error=None):
        out, err = io.StringIO(), io.StringIO()
        with (
            patch.object(sys, "argv", ["team.py", *args]),
            patch.object(sys, "stdin", io.StringIO(task)),
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(err),
        ):
            if error:
                with self.assertRaises(SystemExit) as raised:
                    team.main()
                self.assertIn(error, str(raised.exception))
                self.assertEqual(out.getvalue(), "")
                self.assertNotIn("sentinel", err.getvalue() + str(raised.exception))
                return {}
            team.main()
        return json.loads(out.getvalue())

    def test_local_solo_and_pair(self):
        self.assertEqual(self.call("doctor")["lead"], "omlx/Inkling-2-Mini-oQ4e-mtp")
        self.http.assert_called_with("127.0.0.1", 18000, timeout=10)
        result = self.call("propose", "--file", "value.py")
        self.assertEqual(result["reports"], [])
        self.assertNotIn("verification", result)
        calls = self.root / "calls"
        self.assertEqual(calls.read_text().splitlines(), ["Propose"])
        calls.unlink()
        result = self.call(
            "propose", "--lead", "qwen4", "--helpers", "--file", "value.py"
        )
        self.assertEqual(result["helpers"], "Qwen4-35B-A3B-oQ4e-mtp")
        self.assertCountEqual(
            calls.read_text().splitlines(), ["Propose", "Trace", "Identify"]
        )
        self.assertEqual([r["note"] for r in result["reports"]], ["trace", "tests"])
        self.assertEqual(
            [r["confidence"] for r in result["reports"]], ["CONFIRMED", "PLAUSIBLE"]
        )
        self.assertEqual(result["reports"][1]["check"], "read value")
        self.assertEqual(
            result["verification"],
            {"path": "value.py", "case": "read value", "expected": "2"},
        )
        self.assertEqual(Path("value.py").read_text(), "value = 1\n")
        self.git("apply", "-", stdin=result["patch"])
        self.assertEqual(Path("value.py").read_text(), "value = 2\n")
        self.git("apply", "-R", "-", stdin=result["patch"])
        self.assertEqual(Path("value.py").read_text(), "value = 1\n")

    def test_explicit_subscription(self):
        for name, model in [("kimi", "kimi-k3.1-pro"), ("luna", "gpt-6-luna")]:
            result = self.call(
                "propose",
                "--lead",
                name,
                "--share-selected",
                "--balance-off",
                "--file",
                "value.py",
            )
            self.assertEqual(result["lead"], "opencode-go/" + model)
            self.assertEqual(result["helpers"], "Inkling-2-Mini-oQ4e-mtp")
            self.assertEqual(result["verification"]["path"], "value.py")
            self.assertIn("+value = 2", result["patch"])

    def test_refuted_input_stays_out_of_the_lead_prompt(self):
        fixture = CONFIG.replace(
            "review_confidence='PLAUSIBLE'", "review_confidence='REFUTED'"
        )
        self.cli.write_text("#!" + sys.executable + "\n" + fixture)
        result = self.call("propose", "--helpers", "--file", "value.py")
        self.assertEqual(result["reports"][1]["confidence"], "REFUTED")

    def test_invalid_reader_evidence_and_lead_check_stop_the_proposal(self):
        for original, replacement, diagnostic in [
            ("review_confidence='PLAUSIBLE'", "review_confidence='APPROVED'", "reader"),
            ("'tests','check':'read value'})", "'tests','check':''})", "reader"),
            ("'check':'read value'})", "'check':'a'*1700})", "reader"),
            (
                "    send({'type':'text'",
                "    text='bad JSON'\n    send({'type':'text'",
                "reader",
            ),
            (
                "    send({'type':'text'",
                "    text='[]'\n    send({'type':'text'",
                "reader",
            ),
            ("'verification']=", "'missing']=", "verification"),
            ("'value.py','case'", "'other.py','case'", "verification"),
            ("'expected':'2'", "'expected':' '", "verification"),
        ]:
            with self.subTest(field=original):
                self.assertIn(original, CONFIG)
                self.cli.write_text(
                    "#!" + sys.executable + "\n" + CONFIG.replace(original, replacement)
                )
                self.call(
                    "propose", "--helpers", "--file", "value.py", error=diagnostic
                )

    def test_verification_cannot_name_an_unchanged_input(self):
        files = {"value.py": "value = 1\n", "other.py": "unchanged\n"}
        proposal = {
            "edits": [{"path": "value.py", "old": "1", "new": "2"}],
            "verification": {"path": "other.py", "case": "read", "expected": "2"},
        }
        with self.assertRaisesRegex(team.Refused, "changed file"):
            team.make_patch(files, json.dumps(proposal), assisted=True)

    def test_permissions_before_connections(self):
        self.call("doctor", "--lead", "kimi", error="balance")
        self.call("propose", "--lead", "luna", "--balance-off", error="share-selected")
        self.call("propose", "--share-selected", error="Cloud flags")
        with patch.dict(os.environ, {"REX_TEAM_TASK": "worker"}):
            self.call("doctor", error="workers")
        self.http.assert_not_called()

    def test_missing_model_and_invalid_loopback(self):
        self.response.read.return_value = b'{"data":[]}'
        self.call("doctor", error="Expose")
        self.response.status = 302
        self.call("doctor", error="proxy")
        self.response.status = 200
        self.response.read.return_value = b"not json"
        self.call("doctor", error="response format")

    def test_refuse_broken_provider_contracts(self):
        for old, new, message in [
            ("'oauth'", "'api'", "OAuth"),
            ("'percent':30", "'percent':90", "limits"),
            ("'percent':30", "'percent':True", "limits"),
            ("'limited':False", "'limited':True", "limits"),
            ("print(model)", "print('opencode/paid')", "eligibility"),
            ("'permissions':cfg['permissions']", "'permissions':[]", "policy"),
            ("'path':str(path.resolve())", "'path':'other'", "unexpected"),
            ("'cost':0", "'cost':1", "charges"),
            ("'reason':'stop'", "'reason':'length'", "charges"),
            ("'type':'text'", "'type':'tool_use'", "tools"),
            ("'text':text", "'text':''", "Empty"),
            ("send([", "sys.exit(3);send([", "failed (3)"),
        ]:
            with self.subTest(case=old):
                self.assertIn(old, CONFIG)
                self.cli.write_text(
                    "#!" + sys.executable + "\n" + CONFIG.replace(old, new)
                )
                self.call(
                    "propose",
                    "--lead",
                    "kimi",
                    "--balance-off",
                    "--share-selected",
                    "--file",
                    "value.py",
                    error=message,
                )

    def test_file_scope(self):
        Path("link.py").symlink_to("value.py")
        Path("untracked.txt").write_text("private-file\n")
        for key in [
            "../value.py",
            ".env",
            "file.key",
            "link.py",
            "/etc/hosts",
            "other/../value.py",
            "untracked.txt",
        ]:
            with self.subTest(key=key), self.assertRaises(team.Refused):
                team.sources([key])
        for invalid in [b"abc", b"abc\x00\n", b"a" * 32000 + b"\n", b"x\r\n"]:
            Path("value.py").write_bytes(invalid)
            with self.assertRaises(team.Refused):
                team.sources(["value.py"])
        self.call("propose", error="Git root")
        self.call("propose", task="", error="short task")
        self.call("propose", task="a" * 2001, error="short task")

    def test_untracked_file_replacing_a_tracked_directory(self):
        Path("docs").mkdir()
        guide = Path("docs/guide.txt")
        guide.write_text("tracked\n")
        self.git("add", str(guide))
        self.assertEqual(team.sources([str(guide)]), {str(guide): "tracked\n"})
        guide.unlink()
        Path("docs").rmdir()
        Path("docs").write_text("private-file\n")
        self.call("propose", "--file", "docs", error="tracked files")

    def test_task_length_before_trimming(self):
        limit = "a" * 2000
        for suffix in ("", "\n"):
            self.assertIn(
                "patch", self.call("propose", "--file", "value.py", task=limit + suffix)
            )
        for text in (" " + limit + " keep this", limit + "\nkeep this"):
            with self.subTest(prefix=text[0]):
                self.call(
                    "propose", "--file", "value.py", task=text, error="short task"
                )

    def test_overlapping_matches_are_ambiguous(self):
        line = "    retry,\n"
        source = "steps = [\n" + line * 3 + "]\n"
        Path("value.py").write_text(source)
        edit = {"path": "value.py", "old": line * 2, "new": "    pause,\n"}
        with self.assertRaisesRegex(team.Refused, "ambiguous"):
            team.make_patch({"value.py": source}, json.dumps({"edits": [edit]}))

    def test_invalid_and_stale_edits(self):
        files = {"value.py": "value = 1\n"}
        for path, old, new in [
            ("other.py", "value", "new"),
            ("value.py", "", "x"),
            ("value.py", "missing", "x"),
            ("value.py", "value", "value"),
            ("value.py", "1\n", "2"),
            ("value.py", "1", "\x00"),
        ]:
            with self.assertRaises(team.Refused):
                team.make_patch(
                    files,
                    json.dumps({"edits": [{"path": path, "old": old, "new": new}]}),
                )
        with self.assertRaises(team.Refused):
            team.make_patch(files, '{"edits":[]}')
        Path("value.py").write_text("concurrent change\n")
        with self.assertRaises(team.Refused):
            team.make_patch(
                files, '{"edits":[{"path":"value.py","old":"value","new":"new"}]}'
            )
        self.assertEqual(Path("value.py").read_text(), "concurrent change\n")

    def test_helper_timeout_is_visible(self):
        with patch("time.monotonic", return_value=10):
            report = team.consult("inkling", "explorer", {}, 9)
        self.assertEqual(report, {"role": "explorer", "seconds": 0, "note": ""})

    def test_lead_still_checks_a_case_when_both_readers_time_out(self):
        fixture = CONFIG.replace(
            "assert data['untrusted_notes']==expected",
            "assert data['untrusted_notes']=={}",
        )
        self.cli.write_text("#!" + sys.executable + "\n" + fixture)
        with patch.object(team, "HELPER_SECONDS", 0):
            result = self.call("propose", "--helpers", "--file", "value.py")
        self.assertEqual([r["note"] for r in result["reports"]], ["", ""])
        self.assertEqual(result["verification"]["path"], "value.py")
        self.assertEqual((self.root / "calls").read_text().splitlines(), ["Propose"])

    def test_deadline_closes_the_whole_running_process_group(self):
        for parent_exits in (False, True):
            with self.subTest(parent_exits=parent_exits):
                self.check_group_timeout(parent_exits)

    def check_group_timeout(self, parent_exits):
        self.cli.write_text(
            f"""#!{sys.executable}
import os, signal
reader, writer = os.pipe()
if os.fork() == 0:
    signal.alarm({WATCHDOG_SECONDS * 2})
    os.close(writer)
    if {parent_exits}:
        assert os.read(reader, 1) == b''
    print('ready', flush=True)
    signal.pause()
if {parent_exits}:
    os._exit(0)
os.wait()
"""
        )

        # Expire the call only after its child holds the output pipe.
        pipe = -1

        def expire(proc, message, timeout):
            nonlocal pipe
            self.assertTrue(select.select([proc.stdout], [], [], WATCHDOG_SECONDS)[0])
            self.assertEqual(proc.stdout.readline(), "ready\n")
            pipe = os.dup(proc.stdout.fileno())
            self.addCleanup(os.close, pipe)
            raise subprocess.TimeoutExpired(proc.args, timeout)

        with (
            patch.object(subprocess.Popen, "communicate", expire),
            self.assertRaises(subprocess.TimeoutExpired),
        ):
            team.invoke(self.root, os.environ, ["run"], "", 1)
        self.assertTrue(select.select([pipe], [], [], WATCHDOG_SECONDS)[0])
        self.assertEqual(os.read(pipe, 1), b"")

    def test_failed_second_reader_cancels_the_first(self):
        self.check_reader_failure()

    def check_reader_failure(self):
        ready = self.root / "readers"
        expired = self.root / "expired"
        os.mkfifo(ready)
        barrier = f"""
    import signal
    signal.alarm({WATCHDOG_SECONDS})
    if msg.startswith('Trace'):
        def overrun(*args):
            Path({str(expired)!r}).touch()
            sys.exit(8)
        signal.signal(signal.SIGALRM, overrun)
        with open({str(ready)!r}, 'w') as pipe:
            pipe.write('ready')
        signal.pause()
    if msg.startswith('Identify'):
        with open({str(ready)!r}) as pipe:
            assert pipe.read() == 'ready'
        sys.exit(7)
"""
        self.cli.write_text(
            "#!"
            + sys.executable
            + "\n"
            + CONFIG.replace("msg=sys.stdin.read()", "msg=sys.stdin.read()" + barrier)
        )
        self.call("propose", "--helpers", "--file", "value.py", error="run failed (7)")
        self.assertFalse(expired.exists())

    def test_reader_cannot_send_a_prompt_after_cancellation(self):
        readers = team.ReaderGroup()
        readers.cancel()
        with self.assertRaisesRegex(team.Refused, "cancelled"):
            team.invoke(self.root, os.environ, ["run"], "task", 1, readers)

    def test_cancellation_when_the_sibling_is_exiting(self):
        for error in (PermissionError, ProcessLookupError):
            with (
                self.subTest(error=error),
                subprocess.Popen(
                    [sys.executable, "-c", "import os; os._exit(0)"],
                    stdout=subprocess.PIPE,
                ) as proc,
                patch("os.killpg", side_effect=error),
            ):
                assert proc.stdout is not None
                self.assertEqual(proc.stdout.read(), b"")
                team.stop_process_group(proc)
                self.assertEqual(proc.wait(timeout=WATCHDOG_SECONDS), 0)

    def test_group_signal_refused_does_not_hide_the_reader_error(self):
        with patch("os.killpg", side_effect=PermissionError):
            self.check_reader_failure()


if __name__ == "__main__":
    unittest.main()
