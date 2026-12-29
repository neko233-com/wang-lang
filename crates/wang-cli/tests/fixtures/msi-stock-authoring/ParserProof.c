#include "msi_authoring_request.h"
#include <stdio.h>
#include <stdlib.h>
int main(int argc,char **argv){if(argc!=2)return 2;FILE *f=fopen(argv[1],"rb");if(!f)return 2;uint8_t *data=malloc(WMSI_MAX_REQUEST+1);if(!data)return 2;size_t n=fread(data,1,WMSI_MAX_REQUEST+1,f);fclose(f);WmsiRequest r;int ok=n<=WMSI_MAX_REQUEST&&wmsi_parse(data,(uint32_t)n,&r);if(ok)printf("request PASS files=%u total=%u entry=%u cabinet=%u\n",r.count,r.total,r.entry_index,r.cabinet.n);free(data);return ok?0:1;}
