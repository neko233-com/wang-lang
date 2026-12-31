// Apple arm64 stock CPU window. Only the compiler's fixed value ABI escapes.
// AppKit is main-thread confined. One drawable pixel per logical point.
#import <AppKit/AppKit.h>
#import <pthread.h>
#import "GuiCpuWindowProvider.h"

typedef struct {
    uint8_t record[64], text[1024];
    unsigned length;
} Event;
static struct {
    int64_t handle, epoch, active, issued, pending, painted, sequence;
    unsigned width, height, extent, count;
    bool visible, focused, closing, pendingManaged;
    uint32_t pendingAnchor, pendingHeight;
    uint8_t *front, *stage, missing[32];
    Event queue[32];
} s;
static NSWindow *window;
static int64_t serial;

static uint32_t get32(const void *p) { uint32_t v; memcpy(&v,p,4); return v; }
static int64_t get64(const void *p) { int64_t v; memcpy(&v,p,8); return v; }
static void put32(void *p, uint32_t v) { memcpy(p,&v,4); }
static void put64(void *p, int64_t v) { memcpy(p,&v,8); }
static int check(int64_t handle) {
    if (!pthread_main_np()) return WG_OWNER;
    return handle && s.handle==handle ? WG_OK : WG_STALE;
}
#define CHECK_HANDLE() do { int err=check(handle); if (err) return err; } while(0)

static bool valid(int w, int h) {
    return w>0 && h>0 && w<=4096 && h<=4096 && w*h<=8388608;
}
static Event *append(int kind, int a, int b) {
    // The pump reserves room for all state transitions before dispatch.
    if (s.count>=32) return NULL;
    Event *e=&s.queue[s.count++];
    memset(e,0,sizeof(*e));
    e->record[0]=kind;
    put64(e->record+16,clock_gettime_nsec_np(CLOCK_UPTIME_RAW)/1000);
    put32(e->record+32,a); put32(e->record+36,b);
    return e;
}
static void discard(void) {
    free(s.stage); s.stage=NULL; s.pending=0;
}
static void syncState(bool initial) {
    NSSize size=window.contentView.bounds.size;
    int w=(int)size.width, h=(int)size.height;
    bool visible=window.visible && !window.miniaturized;
    if (initial || s.visible!=visible) {
        s.visible=visible; append(13,visible,0);
    }
    if (valid(w,h) && (w!=s.width || h!=s.height)) {
        discard(); free(s.front); s.front=NULL; s.painted=0;
        s.epoch++; s.width=w; s.height=h;
        s.extent=((w+127)/128)*((h+127)/128)>256 ? 256 : 128;
        Event *e=append(11,w,h);
        if (e) { put32(e->record+40,w*256); put32(e->record+44,h*256); }
    }
    if (initial || s.focused!=window.keyWindow) {
        s.focused=window.keyWindow; append(10,s.focused,0);
    }
}
static void translate(NSEvent *event);
@interface WangCanvas : NSView <NSWindowDelegate,NSTextInputClient> {
    NSString *_marked;
    NSRange _selection;
    uint32_t _anchor, _lineHeight;
    BOOL _managed;
}
- (void)applyAnchor:(uint32_t)anchor height:(uint32_t)height managed:(BOOL)managed;
- (void)cancelComposition;
@end
@implementation WangCanvas
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)windowShouldClose:(id)sender {
    if (!s.closing && append(12,0,0)) s.closing=true;
    return NO; // Owner releases the handle after processing the close request.
}
- (NSSize)windowWillResize:(NSWindow *)sender toSize:(NSSize)size {
    NSSize content=[sender contentRectForFrameRect:NSMakeRect(0,0,size.width,size.height)].size;
    return valid(content.width,content.height) ? size : sender.frame.size;
}
- (void)drawRect:(NSRect)rect {
    if (!s.front) { [[NSColor blackColor] setFill]; NSRectFill(rect); return; }
    CGContextRef ctx=NSGraphicsContext.currentContext.CGContext;
    CGColorSpaceRef rgb=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    // Snapshot storage so deferred compositing cannot reference a retired frame.
    CFDataRef bytes=CFDataCreate(NULL,s.front,s.width*s.height*4);
    CGDataProviderRef data=bytes ? CGDataProviderCreateWithCFData(bytes) : NULL;
    CGImageRef image=rgb && data ? CGImageCreate(s.width,s.height,8,32,s.width*4,rgb,
        kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big,data,NULL,false,kCGRenderingIntentDefault) : NULL;
    if (image && ctx) {
        CGContextSaveGState(ctx);
        CGContextTranslateCTM(ctx,0,self.bounds.size.height);
        CGContextScaleCTM(ctx,1,-1);
        CGContextSetInterpolationQuality(ctx,kCGInterpolationNone);
        CGContextDrawImage(ctx,self.bounds,image);
        CGContextRestoreGState(ctx);
        s.painted=s.active;
    }
    if (image) CGImageRelease(image);
    if (data) CGDataProviderRelease(data);
    if (bytes) CFRelease(bytes);
    if (rgb) CGColorSpaceRelease(rgb);
}
// Only the marked string belongs to AppKit. The editor owns the document,
// selection and undo stack. NSRange counts UTF-16 units; WGIE uses UTF-8.
- (BOOL)hasMarkedText { return _marked.length!=0; }
- (NSRange)markedRange {
    return self.hasMarkedText ? NSMakeRange(0,_marked.length) : NSMakeRange(NSNotFound,0);
}
- (NSRange)selectedRange { return _selection; }
- (NSArray<NSAttributedStringKey> *)validAttributesForMarkedText { return @[]; }
- (NSUInteger)characterIndexForPoint:(NSPoint)point { return NSNotFound; }
- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actual {
    if (!self.window || (_managed && !_anchor)) {
        if (actual) *actual=NSMakeRange(NSNotFound,0);
        return NSZeroRect;
    }
    // The Wang caret is painted at the trailing edge of the selected
    // marked span. AppKit's range counts UTF-16 code units.
    if (actual) *actual=NSMakeRange(NSMaxRange(_selection),0);
    NSRect caret=NSMakeRect(_anchor & 4095,(_anchor>>12)&4095,1,_lineHeight ?: 18);
    return [self.window convertRectToScreen:[self convertRect:caret toView:nil]];
}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    if (actual) *actual=NSMakeRange(NSNotFound,0);
    if (!self.hasMarkedText || range.location>=_marked.length) return nil;
    range.length=MIN(range.length,_marked.length-range.location);
    NSString *part=[_marked substringWithRange:range];
    if (![part canBeConvertedToEncoding:NSUTF8StringEncoding]) return nil;
    if (actual) *actual=range;
    return [[NSAttributedString alloc] initWithString:part];
}
- (void)unmarkText {
    if (self.hasMarkedText) append(9,0,0);
    _marked=nil; _selection=NSMakeRange(0,0);
}
- (void)cancelComposition {
    if (!self.hasMarkedText) return;
    [self unmarkText];
    [self.inputContext discardMarkedText];
}
- (void)windowDidResignKey:(NSNotification *)notification { [self cancelComposition]; }
- (void)windowDidResize:(NSNotification *)notification { [self cancelComposition]; }
- (void)refreshInputPosition {
    if (_anchor || self.hasMarkedText) [self.inputContext invalidateCharacterCoordinates];
}
- (void)windowDidMove:(NSNotification *)notification { [self refreshInputPosition]; }
- (void)windowDidChangeScreen:(NSNotification *)notification { [self refreshInputPosition]; }
- (void)windowDidChangeBackingProperties:(NSNotification *)notification { [self refreshInputPosition]; }
- (void)windowDidBecomeKey:(NSNotification *)notification { [self refreshInputPosition]; }
- (void)applyAnchor:(uint32_t)anchor height:(uint32_t)height managed:(BOOL)managed {
    if (_managed!=managed || (_anchor>>24)!=(anchor>>24)) [self cancelComposition];
    BOOL moved=_anchor!=anchor || _lineHeight!=height || _managed!=managed;
    _anchor=anchor; _lineHeight=height; _managed=managed;
    if (moved) [self.inputContext invalidateCharacterCoordinates];
}
- (BOOL)acceptsText { return !_managed || (_anchor>>24)!=0; }
- (void)keyDown:(NSEvent *)event {
    BOOL composing=self.hasMarkedText;
    if (!_managed && !composing) translate(event);
    unsigned before=s.count;
    if ([self acceptsText] && !(event.modifierFlags & (NSEventModifierFlagCommand|NSEventModifierFlagControl)))
        [self interpretKeyEvents:@[event]];
    // Return, Escape, number keys, arrows, space and deletion can belong
    // exclusively to the input method. Never dispatch them a second time.
    if (_managed && !composing && !self.hasMarkedText && before==s.count) translate(event);
}
- (void)doCommandBySelector:(SEL)command {}
- (NSString *)textValue:(id)value replacing:(NSRange)range {
    NSString *str=[value isKindOfClass:NSAttributedString.class] ? [value string] : value;
    if (![str isKindOfClass:NSString.class] || str.length>1024) return nil;
    // Reject C0/C1 and line breaks without rejecting ZWJ in emoji.
    for (NSUInteger i=0;i<str.length;i++) {
        unichar ch=[str characterAtIndex:i];
        if (ch<32 || (ch>=127 && ch<=159) || ch==0x2028 || ch==0x2029) return nil;
    }
    if (range.location==NSNotFound) return str;
    if (range.location>_marked.length || range.length>_marked.length-range.location) return nil;
    return [(_marked ?: @"") stringByReplacingCharactersInRange:range withString:str];
}
- (void)setMarkedText:(id)value selectedRange:(NSRange)range replacementRange:(NSRange)replacement {
    if (![self acceptsText]) return;
    NSString *str=[self textValue:value replacing:replacement];
    NSData *bytes=[str dataUsingEncoding:NSUTF8StringEncoding];
    if (!bytes.length || bytes.length>1024 || range.location>str.length ||
        range.length>str.length-range.location) { [self unmarkText]; return; }
    NSData *prefix=[[str substringToIndex:range.location] dataUsingEncoding:NSUTF8StringEncoding];
    NSData *selected=[[str substringWithRange:range] dataUsingEncoding:NSUTF8StringEncoding];
    if (!prefix || !selected) { [self unmarkText]; return; }
    Event *e=append(8,(int)prefix.length,(int)selected.length);
    if (!e) return;
    e->length=(unsigned)bytes.length; memcpy(e->text,bytes.bytes,e->length);
    _marked=[str copy]; _selection=range;
}
- (void)insertText:(id)value { [self insertText:value replacementRange:NSMakeRange(NSNotFound,0)]; }
- (void)insertText:(id)value replacementRange:(NSRange)replacement {
    if (![self acceptsText]) return;
    NSString *str=[self textValue:value replacing:replacement];
    NSData *bytes=[str dataUsingEncoding:NSUTF8StringEncoding];
    if (!bytes.length || bytes.length>1024) { [self unmarkText]; return; }
    Event *e=append(7,0,0);
    if (!e) return;
    e->length=(unsigned)bytes.length; memcpy(e->text,bytes.bytes,e->length);
    _marked=nil; _selection=NSMakeRange(0,0);
}
@end

int32_t wg_cpu_window_open(int32_t w,int32_t h,const char *title,size_t len,int32_t policy,int64_t *out) {
    if (!pthread_main_np()) return WG_OWNER;
    if (!out || !valid(w,h) || len>1024 || (!title && len) || (policy!=0 && policy!=1)) return WG_INVALID;
    *out=0;
    if (window || serial==INT64_MAX) return WG_LIMIT;
    @autoreleasepool {
        NSString *name=[[NSString alloc] initWithBytes:title length:len encoding:NSUTF8StringEncoding];
        if (!name || (len && memchr(title,0,len))) return WG_INVALID;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        if (!serial) [NSApp finishLaunching];
        window=[[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,w,h)
            styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
            backing:NSBackingStoreBuffered defer:NO];
        if (!window) return WG_DEVICE;
        window.releasedWhenClosed=NO; window.title=name;
        window.contentMaxSize=NSMakeSize(4096,4096);
        WangCanvas *view=[[WangCanvas alloc] initWithFrame:NSMakeRect(0,0,w,h)];
        window.contentView=view; window.delegate=view; window.acceptsMouseMovedEvents=YES;
        [window makeFirstResponder:view];
        [window center];
        NSMenu *menu=[[NSMenu alloc] initWithTitle:@""];
        NSMenuItem *item=[menu addItemWithTitle:@"" action:NULL keyEquivalent:@""];
        item.submenu=[[NSMenu alloc] initWithTitle:name];
        [item.submenu addItemWithTitle:@"Close" action:@selector(performClose:) keyEquivalent:@"w"].target=window;
        [item.submenu addItemWithTitle:@"Quit" action:@selector(performClose:) keyEquivalent:@"q"].target=window;
        NSApp.mainMenu=menu;
        if (policy) { [window makeKeyAndOrderFront:nil]; [NSApp activateIgnoringOtherApps:YES]; }
        else [window orderBack:nil];
        s.handle=++serial; syncState(true);
        if (!s.width) { wg_cpu_window_close(s.handle); return WG_LIMIT; }
        *out=s.handle;
        return WG_OK;
    }
}
int32_t wg_cpu_window_close(int64_t handle) {
    CHECK_HANDLE();
    @autoreleasepool {
        [(WangCanvas *)window.contentView cancelComposition];
        window.delegate=nil; [window close]; window=nil; NSApp.mainMenu=nil;
        discard(); free(s.front); memset(&s,0,sizeof(s));
    }
    return WG_OK;
}
int32_t wg_cpu_window_resize(int64_t handle,int32_t w,int32_t h) {
    CHECK_HANDLE();
    if (!valid(w,h)) return WG_INVALID;
    if (s.count>26) return WG_LIMIT;
    @autoreleasepool { [window setContentSize:NSMakeSize(w,h)]; syncState(false); }
    return WG_OK;
}
int32_t wg_cpu_window_set_icon(int64_t handle,const uint8_t *icon,size_t len) {
    CHECK_HANDLE();
    return WG_UNSUPPORTED;
}
int32_t wg_cpu_window_app_directory(int64_t handle,uint8_t *out,size_t cap,size_t *written) {
    CHECK_HANDLE();
    if (!written || !out) return WG_INVALID;
    @autoreleasepool {
        // The launch path can be a symlink outside the application bundle.
        // Resolve the executable before removing its last path component.
        // NSURL standardization can shorten /private/var to /var, a
        // symlink that Wang's no-follow file reader correctly rejects.
        const char *binary=NSBundle.mainBundle.executableURL.fileSystemRepresentation;
        char *path=binary ? realpath(binary,NULL) : NULL;
        if (!path) return WG_DEVICE;
        char *leaf=strrchr(path,'/');
        if (!leaf) { free(path); return WG_DEVICE; }
        size_t size=leaf==path ? 1 : (size_t)(leaf-path);
        if (size>WG_MAX_DIRECTORY_BYTES || size>cap) { free(path); return WG_LIMIT; }
        memcpy(out,path,size); *written=size;
        free(path);
        return WG_OK;
    }
}
int32_t wg_cpu_window_info(int64_t handle,uint8_t out[80]) {
    CHECK_HANDLE();
    if (!out) return WG_INVALID;
    memset(out,0,80); memcpy(out,"WGW1",4); out[4]=1; out[6]=80; out[8]=5;
    out[12]=s.visible+2*s.focused+4+(s.front ? 8 : 0);
    put64(out+16,handle); put64(out+24,s.epoch); put64(out+32,s.active); put64(out+40,s.issued);
    put32(out+48,s.width); put32(out+52,s.height); put32(out+56,s.width*256); put32(out+60,s.height*256);
    put32(out+64,s.extent); put64(out+72,s.painted);
    return WG_OK;
}

static void translate(NSEvent *event) {
    if (event.window!=window) return;
    static const uint8_t hid[128]={
        4,22,7,9,11,10,29,27,6,25,100,5,20,26,8,21,
        28,23,30,31,32,33,35,34,46,38,36,45,37,39,48,18,
        24,47,12,19,40,15,13,52,14,51,49,54,56,17,16,55,
        43,44,53,42,0,41,[76]=88,[115]=74,[117]=76,[119]=77,[123]=80,79,81,82
    };
    Event *e=NULL;
    int kind=0;
    switch (event.type) {
        case NSEventTypeKeyDown: case NSEventTypeKeyUp: {
            unsigned key=event.keyCode;
            bool down=event.type==NSEventTypeKeyDown;
            e=append(down?5:6,key<128 ? hid[key] : 0,key);
            if (e && down) e->record[1]=event.ARepeat;
            break;
        }
        case NSEventTypeMouseMoved: case NSEventTypeLeftMouseDragged:
        case NSEventTypeRightMouseDragged: case NSEventTypeOtherMouseDragged: kind=1; break;
        case NSEventTypeLeftMouseDown: case NSEventTypeRightMouseDown:
        case NSEventTypeOtherMouseDown: kind=2; break;
        case NSEventTypeLeftMouseUp: case NSEventTypeRightMouseUp:
        case NSEventTypeOtherMouseUp: kind=3; break;
        case NSEventTypeScrollWheel: kind=4; break;
        default: return;
    }
    if (kind) {
        NSPoint pt=[window.contentView convertPoint:event.locationInWindow fromView:nil];
        if (fabs(pt.x)>1000000 || fabs(pt.y)>1000000 ||
            (kind==2 && !NSPointInRect(pt,window.contentView.bounds))) return;
        int a=0,b=0;
        if (kind==4) {
            double unit=event.hasPreciseScrollingDeltas ? -256 : -23040;
            a=fmax(-16777216,fmin(16777216,event.scrollingDeltaX*unit));
            b=fmax(-16777216,fmin(16777216,event.scrollingDeltaY*unit));
            if (!a && !b) return;
        } else if (kind!=1) {
            if (event.buttonNumber>4) return;
            a=event.buttonNumber+1;
        }
        e=append(kind,a,b);
        if (e) { put32(e->record+24,pt.x*256); put32(e->record+28,pt.y*256); }
    }
    NSEventModifierFlags mods=event.modifierFlags;
    if (e) e->record[2]=((mods & NSEventModifierFlagShift)?1:0) |
        ((mods & (NSEventModifierFlagCommand|NSEventModifierFlagControl))?2:0) |
        ((mods & NSEventModifierFlagOption)?4:0);
}
int32_t wg_cpu_window_poll(int64_t handle,int64_t expected,int32_t limit,uint8_t *out,size_t cap,size_t *written) {
    CHECK_HANDLE();
    if (!out || !written || limit<48 || limit>20528 || limit>cap) return WG_INVALID;
    *written=0;
    if (expected!=s.sequence) return WG_STALE;
    if (expected>INT64_MAX-32) return WG_LIMIT;
    if (!s.count) @autoreleasepool {
        for (int n=0;n<16 && s.count<20;n++) {
            NSEvent *event=[NSApp nextEventMatchingMask:NSEventMaskAny untilDate:NSDate.distantPast
                inMode:NSDefaultRunLoopMode dequeue:YES];
            if (!event) break;
            BOOL click=event.type==NSEventTypeLeftMouseDown;
            if (click) [(WangCanvas *)window.contentView cancelComposition];
            if (event.type!=NSEventTypeKeyDown) translate(event);
            [NSApp sendEvent:event];
            // Let the owner publish a new focus/anchor before the next key.
            if (click || event.type==NSEventTypeKeyDown) break;
        }
        [NSApp updateWindows]; syncState(false);
    }
    unsigned count=0,bytes=0;
    while (count<s.count && bytes+s.queue[count].length<=16384 &&
        48+64*(count+1)+bytes+s.queue[count].length<=limit) bytes+=s.queue[count++].length;
    if (!count && s.count) return WG_CAP;
    memset(out,0,48); memcpy(out,"WGIE",4); out[4]=1; out[6]=48;
    put32(out+8,count); put32(out+12,64); put32(out+16,bytes);
    put64(out+24,handle); put64(out+32,expected); put64(out+40,expected+count);
    unsigned offset=0;
    for (unsigned i=0;i<count;i++) {
        Event *e=&s.queue[i]; uint8_t *p=out+48+64*i;
        memcpy(p,e->record,64); put64(p+8,++s.sequence);
        put32(p+48,offset); put32(p+52,e->length);
        memcpy(out+48+64*count+offset,e->text,e->length); offset+=e->length;
    }
    s.count-=count; memmove(s.queue,s.queue+count,s.count*sizeof(Event));
    *written=48+64*count+bytes;
    return WG_OK;
}

static unsigned tiles(unsigned n) { return (n+s.extent-1)/s.extent; }
int32_t wg_cpu_window_begin(int64_t handle,const uint8_t *m,size_t len) {
    CHECK_HANDLE();
    unsigned count=tiles(s.width)*tiles(s.height);
    if (!m || len!=96 || memcmp(m,"WGCP",4)) return WG_INVALID;
    const bool precise=get32(m+4)==(3|(96<<16));
    const bool managed=precise || get32(m+4)==(2|(96<<16));
    const uint32_t word=get32(m+28);
    // WGCP/3 retains the 12-bit coordinates. Split the high byte into
    // 2 owner bits and 6 height bits. Height changes preserve composition.
    const uint32_t anchor=precise ? word&0x03ffffff : word;
    const uint32_t height=precise ? word>>26 : 18;
    if (precise && word && (!(anchor>>24) || !height ||
        ((anchor>>12)&4095)+height>s.height)) return WG_INVALID;
    if ((!managed && (get32(m+4)!=(1|(96<<16)) || anchor)) ||
        (anchor && (!(anchor>>24) || (anchor&4095)>=s.width || ((anchor>>12)&4095)>=s.height)) ||
        get32(m+8)!=s.width || get32(m+12)!=s.height || get32(m+16)!=s.extent ||
        get32(m+20)!=count || get64(m+32)!=handle || s.pending) return WG_INVALID;
    if (get64(m+40)!=s.epoch || get64(m+48)!=s.active || get64(m+56)<=s.issued) return WG_STALE_REV;
    unsigned dirty=0;
    for (unsigned i=0;i<256;i++) {
        if (m[64+i/8] & (1<<(i%8))) {
            if (i>=count) return WG_INVALID;
            dirty++;
        }
    }
    if (dirty!=get32(m+24)) return WG_INVALID;
    if (!s.front && dirty!=count) return WG_NO_FRAME;
    if (dirty) {
        size_t bytes=s.width*s.height*4;
        s.stage=malloc(bytes);
        if (!s.stage) return WG_LIMIT;
        if (dirty<count) memcpy(s.stage,s.front,bytes);
    }
    memcpy(s.missing,m+64,32);
    s.pendingAnchor=anchor; s.pendingHeight=height; s.pendingManaged=managed;
    s.pending=s.issued=get64(m+56);
    return WG_OK;
}
static int transfer(int index,const uint8_t *src,uint8_t *dst,size_t length,size_t *written) {
    unsigned columns=tiles(s.width);
    if (index<0 || index>=columns*tiles(s.height)) return WG_INVALID;
    unsigned x=index%columns*s.extent, y=index/columns*s.extent;
    unsigned row=MIN(s.extent,s.width-x)*4, rows=MIN(s.extent,s.height-y);
    if (src) {
        uint8_t bit=1<<(index%8);
        if (!(s.missing[index/8]&bit) || length!=row*rows || !s.stage) return WG_INVALID;
        for (size_t i=3;i<length;i+=4) if (src[i]!=255) return WG_INVALID;
        s.missing[index/8]&=~bit;
    } else {
        if (!dst || !written || length<row*rows) return WG_INVALID;
        *written=row*rows;
    }
    for (unsigned i=0;i<rows;i++) {
        size_t offset=4*((y+i)*s.width+x);
        if (src) memcpy(s.stage+offset,src+row*i,row);
        else memcpy(dst+row*i,s.front+offset,row);
    }
    return WG_OK;
}
static int pending(int64_t epoch,int64_t rev) {
    if (!s.pending) return WG_NO_FRAME;
    return epoch==s.epoch && rev==s.pending ? WG_OK : WG_STALE_REV;
}
int32_t wg_cpu_window_write_tile(int64_t handle,int64_t epoch,int64_t rev,int32_t index,const uint8_t *src,size_t length) {
    CHECK_HANDLE();
    int err=pending(epoch,rev);
    return err ? err : transfer(index,src,NULL,length,NULL);
}
int32_t wg_cpu_window_commit(int64_t handle,int64_t epoch,int64_t rev) {
    CHECK_HANDLE();
    int err=pending(epoch,rev);
    if (err) return err;
    for (unsigned i=0;i<32;i++) if (s.missing[i]) return WG_INVALID;
    bool changed=s.stage!=NULL;
    if (changed) { free(s.front); s.front=s.stage; s.stage=NULL; }
    s.active=rev; s.pending=0;
    @autoreleasepool {
        [(WangCanvas *)window.contentView applyAnchor:s.pendingAnchor height:s.pendingHeight managed:s.pendingManaged];
    }
    if (changed || !s.painted) @autoreleasepool {
        [window.contentView setNeedsDisplay:YES]; [window displayIfNeeded];
    } else s.painted=rev;
    return WG_OK;
}
int32_t wg_cpu_window_cancel(int64_t handle,int64_t epoch,int64_t rev) {
    CHECK_HANDLE();
    int err=pending(epoch,rev);
    if (!err) discard();
    return err;
}
int32_t wg_cpu_window_readback_tile(int64_t handle,int64_t epoch,int64_t rev,int32_t index,uint8_t *out,size_t cap,size_t *written) {
    CHECK_HANDLE();
    if (!s.front) return WG_NO_FRAME;
    if (epoch!=s.epoch || rev!=s.active) return WG_STALE_REV;
    return transfer(index,NULL,out,cap,written);
}
