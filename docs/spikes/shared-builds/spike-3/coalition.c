// Prints each pid's resource and jetsam coalition ids (proc_pidinfo flavor 20, PROC_PIDCOALITIONINFO, from xnu's private proc_info.h).
#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
struct coal { uint64_t id[2]; uint64_t r1,r2,r3; };
int main(int argc,char**argv){
  for(int i=1;i<argc;i++){ struct coal c={0}; int pid=atoi(argv[i]); int got=proc_pidinfo(pid,20,0,&c,sizeof c);
    printf("%d\tresource=%llu\tjetsam=%llu%s\n",pid,c.id[0],c.id[1],got==sizeof c?"":"\t(unread)"); }
  return 0;
}
