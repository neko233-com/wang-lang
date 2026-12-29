#include <assert.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
typedef struct D { char*data;size_t len,cap,owner_len;struct D*owner; } D;
typedef struct { int64_t strong,tag,payload; } Result;
extern int64_t wang_font_face_begin(int64_t,int64_t,int64_t),wang_font_face_append(int64_t,int64_t,int64_t),wang_font_face_finish(int64_t),wang_font_face_abort(int64_t),wang_result_release(int64_t,int64_t);
static int64_t arg(D*d){return (int64_t)(intptr_t)d;}
static int64_t ok(int64_t r){Result*b=(Result*)(intptr_t)r;assert(b&&b->tag==0);int64_t out=b->payload;wang_result_release(r,1);return out;}
static void err(int64_t r,const char*e){Result*b=(Result*)(intptr_t)r;assert(b&&b->tag==1);D*s=(D*)(intptr_t)b->payload;assert(s&&s->len==strlen(e)&&!memcmp(s->data,e,s->len));wang_result_release(r,1);}
int main(){char digest[65];memset(digest,'0',64);digest[64]=0;D pin={digest,64,64,0,NULL};char data[12]={0};D owned={data,12,12,0,NULL};D view={data,12,12,0,&owned};D stale={data,12,12,1,NULL};D badcap={data,12,11,0,NULL};D badptr={NULL,12,12,0,NULL};int64_t u=ok(wang_font_face_begin(12,arg(&pin),0));err(wang_font_face_append(u,0,arg(&view)),"InvalidFontArgument");err(wang_font_face_append(u,0,arg(&stale)),"InvalidFontArgument");err(wang_font_face_append(u,0,arg(&badcap)),"InvalidFontArgument");err(wang_font_face_append(u,0,arg(&badptr)),"InvalidFontArgument");assert(ok(wang_font_face_append(u,0,arg(&owned)))==1);err(wang_font_face_finish(u),"FontDigestMismatch");owned.owner=&owned;u=ok(wang_font_face_begin(12,arg(&pin),0));assert(ok(wang_font_face_append(u,0,arg(&owned)))==1);assert(ok(wang_font_face_abort(u))==1);puts("exact native adapter canonical owned null/self and forged view/cap/owner_len rejection PASS");}
