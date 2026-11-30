import sys
p = sys.argv[1]
s = open(p).read()
if "fail-fast" not in s:
    s = s.replace("[profile.default]\n", "[profile.default]\nfail-fast = false\n", 1)
    open(p, "w").write(s)
print(open(p).read())
