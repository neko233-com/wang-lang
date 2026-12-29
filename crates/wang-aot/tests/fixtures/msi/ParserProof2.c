#include "msi_authoring_request2.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(int argc,char **argv){
 if(argc!=2)return 2;FILE *f=fopen(argv[1],"rb");if(!f)return 2;
 uint8_t *data=malloc(WMSI2_MAX_REQUEST+1);if(!data){fclose(f);return 2;}
 uint32_t accepted=0,rejected=0,legacy=0,row=0;
 for(;;){
  uint8_t header[5];size_t got=fread(header,1,5,f);if(!got)break;if(got!=5)return 3;
  uint32_t len=wmsi_u32(header+1);if(len>WMSI2_MAX_REQUEST+1||fread(data,1,len,f)!=len)return 3;
  WmsiLocalizedRequest r,unchanged;memset(&r,0xa5,sizeof(r));memset(&unchanged,0xa5,sizeof(unchanged));
  int ok=wmsi_parse2(data,len,&r);WmsiRequest old;int v1=wmsi_parse(data,len,&old);row++;
  if(header[0]==1){
   if(!ok||v1||r.common.count!=3||r.common.total!=8||r.common.entry_index!=0||r.common.cabinet.n!=117||r.common.entry.n!=12||
      ((r.flags&WMSI2_MENU)!=0)!=(r.menu.guid.n!=0)||((r.flags&WMSI2_DESKTOP)!=0)!=(r.desktop.guid.n!=0)){fprintf(stderr,"bad accepted case %u\n",row);return 4;}
   accepted++;
  }else{
   if(ok||memcmp(&r,&unchanged,sizeof(r))||v1!=(header[0]==2)){fprintf(stderr,"bad refused case %u ok=%d v1=%d\n",row,ok,v1);return 5;}
   if(header[0]==2)legacy++;else rejected++;
  }
 }
 if(ferror(f)){fclose(f);free(data);return 3;}fclose(f);free(data);
 printf("isolated WMSI2 C parser accepted %u, refused %u unchanged outputs, WMSI1 positive-only version isolation %u\n",accepted,rejected,legacy);return 0;
}
