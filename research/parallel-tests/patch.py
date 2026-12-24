import re,sys
src=open(sys.argv[1]).read(); rt=open(sys.argv[2]).read()
def drop(src,head):
    i=src.rindex(head); j=src.index("\n    }\n",i)+7
    return src[:i]+src[j:]
for h in ("    pub fn start_run(","    pub fn finish_run(","    pub fn run_test(","    fn failure_record("): src=drop(src,h)
a="        *FAILED_RECORD.lock().unwrap() = Some(record);"
assert src.count(a)==1
src=src.replace(a,"        THREAD_RECORD.set(Some(record.clone()));\n"+a)
k="    pub fn run_marker() ->"
src=src.replace(k,rt+"\n"+k)
open(sys.argv[3],"w").write(src)
