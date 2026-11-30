// One TSV line every 5 s: time, load, busy cores, each 6-core block's busy %, recommended-cores mask, memory pressure level.
#include <mach/mach.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>
#include <sys/sysctl.h>
static processor_info_array_t snap(natural_t *n){processor_info_array_t a; mach_msg_type_number_t c; host_processor_info(mach_host_self(),PROCESSOR_CPU_LOAD_INFO,n,&a,&c); return a;}
int main(int argc,char**argv){
  int count=argc>1?atoi(argv[1]):12; natural_t n;
  printf("utc\tload1\tbusy\tcpu0-5\tcpu6-11\tcpu12-17\trecommended\tpressure\n");
  processor_info_array_t a=snap(&n);
  for(int k=0;k<count;k++){
    sleep(5); processor_info_array_t b=snap(&n);
    double sum=0,cl[3]={0};
    for(unsigned i=0;i<n;i++){unsigned long t=0,idle; for(int s=0;s<CPU_STATE_MAX;s++) t+=b[i*CPU_STATE_MAX+s]-a[i*CPU_STATE_MAX+s];
      idle=b[i*CPU_STATE_MAX+CPU_STATE_IDLE]-a[i*CPU_STATE_MAX+CPU_STATE_IDLE]; double u=t?100.0*(t-idle)/t:0; sum+=u; cl[i/6]+=u;}
    vm_deallocate(mach_task_self(),(vm_address_t)a,n*CPU_STATE_MAX*sizeof(integer_t)); a=b;
    double l[3]; getloadavg(l,3); unsigned long long rec=0; size_t sz=sizeof rec; sysctlbyname("kern.sched_recommended_cores",&rec,&sz,NULL,0);
    int pl=0; sz=sizeof pl; sysctlbyname("kern.memorystatus_vm_pressure_level",&pl,&sz,NULL,0);
    char ts[32]; time_t now=time(NULL); strftime(ts,sizeof ts,"%H:%M:%S",gmtime(&now));
    printf("%s\t%.1f\t%.1f\t%.0f\t%.0f\t%.0f\t0x%llx\t%d\n",ts,l[0],sum/100,cl[0]/6,cl[1]/6,cl[2]/6,rec,pl); fflush(stdout);
  }
  return 0;
}
