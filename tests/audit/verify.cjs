// Run with Node as an audit tool. The compiler and generated images do not load Node.
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const {spawnSync} = require("node:child_process");
const {prepare,pairs,malformed,historical} = require("./corpus.cjs");
const [mode,workspace,compilerArgument]=process.argv.slice(2);
if (!path.isAbsolute(workspace)) throw Error("supply an absolute temporary workspace");
if (mode==="prepare") {prepare(workspace); return;}
if (!["native","negative"].includes(mode)) throw Error("use prepare, native or negative");
const folder=fs.mkdtempSync(path.join(workspace,mode+" audit "));
const compiler=path.join(folder,"syle.exe");
fs.copyFileSync(compilerArgument,compiler);
const cwd=path.join(folder,"different cwd"), outputDir=path.join(folder,"nested","output files");
fs.mkdirSync(cwd); fs.mkdirSync(outputDir,{recursive:true});
const input=path.join(folder,"audit input.syl"), exe=path.join(outputDir,"observed.exe");
const observations=path.join(folder,"observations.tsv");
fs.writeFileSync(observations,"id\texpected\tstatus\tstdout_hex\tstderr_hex\n");
function processResult(command,args,cleanPath=false) {
    const env={...process.env};
    delete env.SYLE_TIMINGS;
    if(cleanPath) {
        for(const k of Object.keys(env)) if(k.toUpperCase()==="PATH") delete env[k];
        env.PATH="";
    }
    const child=spawnSync(command,args,{cwd,env,timeout:15000,maxBuffer:65536,windowsHide:true});
    if(child.error) throw child.error;
    assert.equal(child.signal,null);
    return child;
}
function record(id,expected,r) {
    fs.appendFileSync(observations,[id,expected,r.status,r.stdout.toString("hex"),r.stderr.toString("hex")].join("\t")+"\n");
}
if (mode==="native") {
    const cases=pairs().flatMap(([id,a,b,,expected])=>[[id+"a",a,expected],[id+"b",b,expected]]).concat(historical());
    for(const [id,source,expected] of cases) {
        fs.writeFileSync(input,source);
        const built=processResult(compiler,["build",input,"-o",exe],true);
        assert.equal(built.status,0,id+" "+built.stderr);
        assert.equal(built.stdout.length+built.stderr.length,0);
        const r=processResult(exe,[],true);
        record(id,expected,r);
        const fault=/^R00[12]$/.test(expected);
        assert.equal(r.status,fault?1:0,id);
        assert.deepEqual(r.stdout,Buffer.from(fault?"":expected+"\n"),id);
        assert.deepEqual(r.stderr,Buffer.from(fault?expected+"\n":""),id);
        if (id==="L0-0") fs.copyFileSync(exe,path.join(folder,"acceptance.exe"));
        fs.unlinkSync(exe);
    }
    // Only the newly created sentinel is made read-only. Restore it on every return.
    fs.writeFileSync(exe,"keep",{flag:"wx"}); fs.chmodSync(exe,0o444);
    try {
        const refused=processResult(compiler,["build",input,"-o",exe],true);
        assert.equal(refused.status,1); assert.match(refused.stderr.toString(),/already exists/);
        assert.equal(fs.readFileSync(exe,"utf8"),"keep");
    } finally { fs.chmodSync(exe,0o666); }
    assert.ok(!fs.readdirSync(outputDir).some(x=>x.startsWith(".syle-build-")));
} else {
    for(const [id,source,code] of malformed()) {
        fs.writeFileSync(input,source);
        const r=processResult(compiler,["check",input],true);
        record(id,code,r);
        assert.equal(r.status,1,id); assert.equal(r.stdout.length,0,id);
        const lines=r.stderr.toString("utf8").split("\n");
        const header=lines[0].slice(input.length);
        assert.ok(lines[0].startsWith(input+":"));
        const match=/^:\d+:\d+-\d+:\d+ bytes \[(\d+),(\d+)\): error (G\d{3}) \([^)]+\) .+/.exec(header);
        assert.ok(match,id+" "+header);
        assert.equal(match[3],code,id);
        assert.ok(Number(match[1])<=Number(match[2]) && Number(match[2])<=source.length,id);
    }
}
console.log(observations);
