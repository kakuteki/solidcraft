import sys,json,subprocess,glob,os
cli,*dirs=sys.argv[1:]
for d in dirs:
  for f in sorted(glob.glob(d+"/*.json")):
    r=subprocess.run([cli,"run",f,"--results","--param-check","strict"],capture_output=True,text=True,encoding="utf8")
    try:
        j=json.loads(r.stdout)
        if isinstance(j,dict) and j.get("error"): o="ERR "+j["error"]["error"].replace("\n"," ")[:260]
        else:
            j=j if isinstance(j,list) else j["results"]; l=j[-1]
            if "bodies" in l: b=l["bodies"][0]; k=b["kernel"]; o=f"OK {b['area_mm2']:.9g} faces {k['faces']} edges {k['edges']} shells {k['shells']}"+(" BLENDED" if "blended" in json.dumps(j[-2]) else "")
            else: o="OK "+" ".join(f"{x['name']}:{x['area']:.7g}" for x in l["faces"])
    except Exception as e: o=f"BAD {e!r} {r.stderr[-200:]}"
    ks=[x for x in r.stderr.splitlines() if x.startswith('KERNEL')]
    if ks and 'ERR' in o: o+=' ~~ '+ks[-1][:400]
    print("CASE",os.path.basename(f)[:-5],"|",o,flush=True)
