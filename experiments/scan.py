"""Compare warm scans on unpacked registry archives. Run after cargo fetch in each project."""
import csv, json, os, pathlib, statistics, subprocess, sys, time
from shutil import which

def run(args, root):
    started=time.perf_counter()
    p=subprocess.run(args,cwd=root,capture_output=True,timeout=90,env=dict(os.environ,CARGO_NET_OFFLINE="true"))
    elapsed=(time.perf_counter()-started)*1000
    if p.returncode not in ([0,1] if 'depdiet' not in args[0] else [0]):
        raise RuntimeError(p.stderr.decode(errors='replace')[-200:])
    return elapsed,json.loads(p.stdout)

commands=[[which("cargo-depdiet"),"--json"],[which("cargo-machete"),"--json"],[which("cargo-shear"),"--format=json","--frozen"]]
writer=csv.writer(sys.stdout,lineterminator=chr(10))
writer.writerow(["project","depdiet_ms","machete_ms","shear_ms","packages","direct","duplicate_names","machete_findings","shear_findings"])
for root in sorted(pathlib.Path(sys.argv[1]).iterdir()):
    if not (root/"Cargo.lock").is_file():
        continue
    samples=[[],[],[]]
    reports=[{}, {}, {}]
    for round_id in range(4):
        for i in range(3):
            j=(i+round_id)%3
            try:
                elapsed,reports[j]=run(commands[j],root)
                if round_id:
                    samples[j].append(elapsed)
            except (ValueError,RuntimeError,subprocess.TimeoutExpired) as error:
                print(root.name,j,error,file=sys.stderr)
    d,m,s=reports
    writer.writerow([root.name,*[round(statistics.median(t),1) if len(t)==3 else None for t in samples],*[len(d.get(key,[])) for key in ["packages","direct","duplicates"]],sum(len(v) for v in m.values()),len(s.get("findings",[]))])
    sys.stdout.flush()
