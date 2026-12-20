"""Offline Codex app-server smoke test. No model turn, user profile or real workspace."""
from contextlib import ExitStack
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import threading
import time

def run(codex, binary):
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
        env = {k:os.environ[k] for k in ("SystemRoot","PATH","TEMP","TMP","COMSPEC")}
        env.update(CODEX_HOME=tmp, USERPROFILE=tmp, HOME=tmp, GIT_ALLOW_PROTOCOL="file")
        def spawn(args):
            child = subprocess.Popen(args, cwd=tmp, env=env, text=True, encoding="utf8",
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                creationflags=subprocess.CREATE_NO_WINDOW)
            timer=threading.Timer(65, child.kill)
            timer.start()
            def close():
                child.stdin.close()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
                timer.cancel()
            stack.callback(close)
            return child

        host = spawn([binary])
        grant=json.loads(host.stdout.readline())
        env.update(AXIS_TOKEN=grant["token"], AXIS_CHANNEL=grant["channel"])
        (Path(tmp)/"config.toml").write_text(f"""
[features]
plugins = false
[mcp_servers.axis]
command = {json.dumps(str(binary))}
args = ["--mcp"]
env_vars = ["AXIS_CHANNEL","AXIS_TOKEN"]
""",encoding="utf8")
        version=subprocess.check_output([codex,"--version"],env=env,cwd=tmp,text=True,creationflags=subprocess.CREATE_NO_WINDOW).strip()
        client=spawn([codex,"app-server"])
        seq=0
        def local(cmd):
            host.stdin.write(cmd+"\n")
            host.stdin.flush()
            return json.loads(host.stdout.readline())
        def send(**msg):
            client.stdin.write(json.dumps(msg)+"\n")
            client.stdin.flush()
        def rpc(method,**params):
            nonlocal seq
            seq+=1
            send(method=method,params=params,id=seq)
            for line in client.stdout:
                reply=json.loads(line)
                if reply.get("id")==seq:
                    if "error" in reply:
                        raise RuntimeError(method,reply["error"]["code"])
                    return reply["result"]
            raise EOFError(method)
        rpc("initialize",clientInfo=dict(name="axis_lab",version="0.1"),capabilities=dict(experimentalApi=True))
        send(method="initialized")
        thread=rpc("thread/start",ephemeral=True,sandbox="read-only")["thread"]["id"]
        for _ in range(30):
            servers=rpc("mcpServerStatus/list",threadId=thread)["data"]
            tools=next((s["tools"] for s in servers if s["name"]=="axis"),{})
            if tools:break
            time.sleep(.25)
        assert {"get","shift","undo","navigate"}.issubset(tools), "missing scoped tools"
        def ask(name,**args):
            reply=rpc("mcpServer/tool/call",threadId=thread,server="axis",tool=name,arguments=args)
            assert env["AXIS_TOKEN"] not in json.dumps(reply)
            return json.loads(reply["content"][0]["text"])
        initial=ask("get",id="T2")
        args=dict(id="T2",days=3,key="once",revision=initial["revision"])
        receipt=ask("shift",**args)
        assert receipt["ends"]["T2"]=="2026-12-09"
        assert ask("shift",**args)==receipt
        assert ask("get",id="T2")["revision"]==receipt["revision"]==2
        undo=ask("undo",key="revert",opId=receipt["opId"],revision=2)
        assert undo["revision"]==3 and ask("get",id="T2")["end"]==initial["end"]
        assert local("status")["visible"] is False
        target=dict(id="T2",project="A",view="gantt",date="2026-12-06")
        assert ask("navigate",**target)["opened"]
        state=local("status")
        assert state["visible"] and state["navigation"]==[target]
        assert local("revoke")["revoked"] and ask("get",id="T2")["code"]=="UNAUTHORIZED"
        assert local("quit")["alive"] is False
        host.wait(timeout=5)
        try:
            closed=rpc("mcpServer/tool/call",threadId=thread,server="axis",tool="get",arguments=dict(id="T2"))
        except RuntimeError:
            pass
        else:
            assert closed.get("isError"),"unexpected access after exit"
        print(json.dumps(dict(version=version,tools=len(tools),initial=initial["end"],shift=receipt["ends"]["T2"],
            op=receipt["opId"],retry="same",undo=undo["opId"],backgroundWakes=0,explicitWakes=len(state["navigation"]),
            revoked="denied",afterExit="unavailable")))

if __name__=="__main__":
    run(*(Path(arg).resolve(strict=True) for arg in sys.argv[1:]))
