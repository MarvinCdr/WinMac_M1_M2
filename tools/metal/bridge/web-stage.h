// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
// WINMAC_ONLINE: the web pages a server shows over the game (entry 33), in one clear web view on the game's window.
// Included once, inside the bridge source, after the mouse look. Nothing is made until a page is.
#import <WebKit/WebKit.h>

#define MOD_NUI_FOCUS_CURSOR 1u
#define MOD_NUI_FOCUS_KEYBOARD 2u
enum {
    MOD_NUI_ACT_SET_VISIBLE = 3,
    MOD_NUI_ACT_EVAL_JS = 5,
    MOD_NUI_ACT_POLL_MESSAGE = 6,
    MOD_NUI_ACT_DESTROY = 7,
    MOD_NUI_ACT_SITE_BEGIN = 8,
    MOD_NUI_ACT_SITE_PUT_FILE = 9,
    MOD_NUI_ACT_SITE_REMOVE = 10,
    MOD_NUI_ACT_STAGE_START = 11,
    MOD_NUI_ACT_SET_FOCUS = 12,
};
static _Atomic uint32_t mod_nui_focus_bits;

// ============================================================================
// Transparent Click-Through WKWebView NUI Stage (lazy; 0 cost until used)
// ============================================================================

#define MOD_NUI_RING_CAP 256
#define MOD_NUI_MAX_MSG (128u * 1024u)
#define MOD_NUI_MAX_SITE_BYTES (16u * 1024u * 1024u)
#define MOD_NUI_MAX_SITES 128u

@interface WinMacModWebView : WKWebView
@property (nonatomic, assign) BOOL fdsInteractive;
@end

@implementation WinMacModWebView
- (NSView *)hitTest:(NSPoint)point
{
    if (!self.fdsInteractive || self.hidden) {
        return nil;
    }
    return [super hitTest:point];
}
@end

static os_unfair_lock mod_nui_rx_lock = OS_UNFAIR_LOCK_INIT;
static char *mod_nui_rx_buf[MOD_NUI_RING_CAP];
static uint32_t mod_nui_rx_len[MOD_NUI_RING_CAP];
static uint32_t mod_nui_rx_head, mod_nui_rx_tail, mod_nui_rx_count;

static void mod_nui_rx_push(const char *utf8, size_t len)
{
    if (!utf8 || len == 0) return;
    if (len > MOD_NUI_MAX_MSG) len = MOD_NUI_MAX_MSG;
    char *copy = malloc(len + 1);
    if (!copy) return;
    memcpy(copy, utf8, len);
    copy[len] = '\0';

    os_unfair_lock_lock(&mod_nui_rx_lock);
    if (mod_nui_rx_count == MOD_NUI_RING_CAP) {
        free(mod_nui_rx_buf[mod_nui_rx_head]);
        mod_nui_rx_buf[mod_nui_rx_head] = NULL;
        mod_nui_rx_len[mod_nui_rx_head] = 0;
        mod_nui_rx_head = (mod_nui_rx_head + 1) % MOD_NUI_RING_CAP;
        mod_nui_rx_count--;
    }
    mod_nui_rx_buf[mod_nui_rx_tail] = copy;
    mod_nui_rx_len[mod_nui_rx_tail] = (uint32_t)len;
    mod_nui_rx_tail = (mod_nui_rx_tail + 1) % MOD_NUI_RING_CAP;
    mod_nui_rx_count++;
    os_unfair_lock_unlock(&mod_nui_rx_lock);
}

static void mod_nui_rx_clear(void)
{
    os_unfair_lock_lock(&mod_nui_rx_lock);
    for (uint32_t i = 0; i < MOD_NUI_RING_CAP; i++) {
        free(mod_nui_rx_buf[i]);
        mod_nui_rx_buf[i] = NULL;
        mod_nui_rx_len[i] = 0;
    }
    mod_nui_rx_head = mod_nui_rx_tail = mod_nui_rx_count = 0;
    os_unfair_lock_unlock(&mod_nui_rx_lock);
}

// Clean-room jQuery-compatible subset served at `/.sixm/jquery.js` for legacy
// FiveM/RP NUI pages referencing `nui://game/ui/jquery.js`.
static NSData *mod_nui_jquery_shim_data(void)
{
    static NSData *cached;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        static const char kShim[] =
            "(function(w,d){\n"
            "'use strict';\n"
            "function arr(x){\n"
            "  if(!x)return [];\n"
            "  if(x instanceof Q)return x.e;\n"
            "  if(typeof x==='string'){\n"
            "    var s=x.trim();\n"
            "    if(s[0]==='<'){\n"
            "      var t=d.createElement('template');t.innerHTML=s;\n"
            "      return Array.prototype.slice.call(t.content.childNodes);\n"
            "    }\n"
            "    return Array.prototype.slice.call(d.querySelectorAll(s));\n"
            "  }\n"
            "  if(x===w||x===d||x.nodeType)return [x];\n"
            "  if(typeof x.length==='number')return Array.prototype.slice.call(x);\n"
            "  return [];\n"
            "}\n"
            "function Q(sel){\n"
            "  this.e=arr(sel);this.length=this.e.length;\n"
            "  for(var i=0;i<this.e.length;i++)this[i]=this.e[i];\n"
            "}\n"
            "function $(s){\n"
            "  if(typeof s==='function'){\n"
            "    if(d.readyState!=='loading')s($);else d.addEventListener('DOMContentLoaded',function(){s($);});\n"
            "    return $(d);\n"
            "  }\n"
            "  return new Q(s);\n"
            "}\n"
            "var fn=Q.prototype=$.fn={\n"
            "  each:function(cb){for(var i=0;i<this.e.length;i++)if(cb.call(this.e[i],i,this.e[i])===false)break;return this;},\n"
            "  find:function(s){var out=[];this.each(function(){if(this.querySelectorAll)out.push.apply(out,this.querySelectorAll(s));});return $(out);},\n"
            "  children:function(){var out=[];this.each(function(){if(this.children)out.push.apply(out,this.children);});return $(out);},\n"
            "  parent:function(){var out=[];this.each(function(){if(this.parentElement)out.push(this.parentElement);});return $(out);},\n"
            "  closest:function(s){var out=[];this.each(function(){var c=this.closest&&this.closest(s);if(c)out.push(c);});return $(out);},\n"
            "  first:function(){return $(this.e[0]);},last:function(){return $(this.e[this.e.length-1]);},\n"
            "  eq:function(i){return $(this.e[i<0?this.e.length+i:i]);},\n"
            "  on:function(ev,sel,cb){\n"
            "    if(typeof sel==='function'){cb=sel;sel=null;}\n"
            "    var evs=String(ev).split(/\\s+/);\n"
            "    return this.each(function(){var el=this;\n"
            "      evs.forEach(function(t){\n"
            "        var name=t.split('.')[0];if(!name)return;\n"
            "        var h=function(e){\n"
            "          if(!sel)return cb.call(el,e);\n"
            "          var m=e.target&&e.target.closest&&e.target.closest(sel);\n"
            "          if(m&&el.contains(m))return cb.call(m,e);\n"
            "        };\n"
            "        el._jq=el._jq||[];el._jq.push([name,cb,h]);el.addEventListener(name,h);\n"
            "      });\n"
            "    });\n"
            "  },\n"
            "  off:function(ev,cb){\n"
            "    var name=ev?String(ev).split('.')[0]:'';\n"
            "    return this.each(function(){if(!this._jq)return;\n"
            "      this._jq=this._jq.filter(function(r){\n"
            "        if((!name||r[0]===name)&&(!cb||r[1]===cb)){this.removeEventListener(r[0],r[2]);return false;}\n"
            "        return true;\n"
            "      },this);\n"
            "    });\n"
            "  },\n"
            "  trigger:function(ev){return this.each(function(){this.dispatchEvent(new Event(ev,{bubbles:true,cancelable:true}));});},\n"
            "  text:function(v){if(v===undefined)return this.e[0]?this.e[0].textContent:'';return this.each(function(){this.textContent=v;});},\n"
            "  html:function(v){if(v===undefined)return this.e[0]?this.e[0].innerHTML:'';return this.each(function(){this.innerHTML=v;});},\n"
            "  val:function(v){if(v===undefined)return this.e[0]?this.e[0].value:'';return this.each(function(){this.value=v;});},\n"
            "  empty:function(){return this.each(function(){this.innerHTML='';});},\n"
            "  remove:function(){return this.each(function(){if(this.parentNode)this.parentNode.removeChild(this);});},\n"
            "  append:function(x){return this.each(function(){var el=this;if(typeof x==='string')el.insertAdjacentHTML('beforeend',x);else arr(x).forEach(function(n){el.appendChild(n);});});},\n"
            "  prepend:function(x){return this.each(function(){var el=this;if(typeof x==='string')el.insertAdjacentHTML('afterbegin',x);else arr(x).forEach(function(n){el.insertBefore(n,el.firstChild);});});},\n"
            "  show:function(){return this.each(function(){if(this.style){this.style.display=this._jqd||'';if(getComputedStyle(this).display==='none')this.style.display='block';}});},\n"
            "  hide:function(){return this.each(function(){if(this.style){if(this.style.display&&this.style.display!=='none')this._jqd=this.style.display;this.style.display='none';}});},\n"
            "  toggle:function(f){return this.each(function(){var s=f!==undefined?!!f:getComputedStyle(this).display==='none';$(this)[s?'show':'hide']();});},\n"
            "  fadeIn:function(ms,cb){this.show();if(typeof ms==='function')ms();else if(cb)cb();return this;},\n"
            "  fadeOut:function(ms,cb){this.hide();if(typeof ms==='function')ms();else if(cb)cb();return this;},\n"
            "  css:function(k,v){\n"
            "    if(typeof k==='object')return this.each(function(){for(var p in k)this.style[p]=k[p];});\n"
            "    if(v===undefined)return this.e[0]?getComputedStyle(this.e[0])[k]:'';\n"
            "    return this.each(function(){this.style[k]=v;});\n"
            "  },\n"
            "  attr:function(k,v){if(v===undefined)return this.e[0]?this.e[0].getAttribute(k):undefined;return this.each(function(){this.setAttribute(k,v);});},\n"
            "  removeAttr:function(k){return this.each(function(){this.removeAttribute(k);});},\n"
            "  prop:function(k,v){if(v===undefined)return this.e[0]?this.e[0][k]:undefined;return this.each(function(){this.e?0:(this[k]=v);});},\n"
            "  data:function(k,v){if(v===undefined)return this.e[0]?this.e[0].dataset[k]:undefined;return this.each(function(){this.dataset[k]=v;});},\n"
            "  addClass:function(c){var cs=String(c).trim().split(/\\s+/);return this.each(function(){var el=this;cs.forEach(function(n){if(n)el.classList.add(n);});});},\n"
            "  removeClass:function(c){var cs=String(c).trim().split(/\\s+/);return this.each(function(){var el=this;cs.forEach(function(n){if(n)el.classList.remove(n);});});},\n"
            "  toggleClass:function(c,f){return this.each(function(){this.classList.toggle(c,f);});},\n"
            "  hasClass:function(c){return !!(this.e[0]&&this.e[0].classList.contains(c));},\n"
            "  is:function(s){return !!(this.e[0]&&this.e[0].matches&&this.e[0].matches(s));},\n"
            "  width:function(){return this.e[0]?this.e[0].clientWidth:0;},\n"
            "  height:function(){return this.e[0]?this.e[0].clientHeight:0;},\n"
            "  scrollTop:function(v){if(v===undefined)return this.e[0]?this.e[0].scrollTop:0;return this.each(function(){this.scrollTop=v;});},\n"
            "  focus:function(){if(this.e[0]&&this.e[0].focus)this.e[0].focus();return this;},\n"
            "  blur:function(){if(this.e[0]&&this.e[0].blur)this.e[0].blur();return this;},\n"
            "  ready:function(cb){$(cb);return this;}\n"
            "};\n"
            "['click','submit','keyup','keydown','keypress','change','input','mouseenter','mouseleave'].forEach(function(n){\n"
            "  fn[n]=function(cb){return cb?this.on(n,cb):this.trigger(n);};\n"
            "});\n"
            "$.ajax=function(o){\n"
            "  var url=o.url,m=(o.type||o.method||'GET').toUpperCase();\n"
            "  var body=o.data;if(body&&typeof body==='object')body=JSON.stringify(body);\n"
            "  return fetch(url,{method:m,body:m==='GET'||m==='HEAD'?undefined:body,headers:o.headers||{'Content-Type':'application/json'}})\n"
            "    .then(function(r){return r.text().then(function(t){var v=t;try{v=JSON.parse(t);}catch(e){}if(o.success)o.success(v,'success',r);return v;});})\n"
            "    .catch(function(e){if(o.error)o.error(null,'error',e);});\n"
            "};\n"
            "$.post=function(url,data,cb){if(typeof data==='function'){cb=data;data=undefined;}return $.ajax({url:url,type:'POST',data:data,success:cb});};\n"
            "$.get=function(url,data,cb){if(typeof data==='function'){cb=data;data=undefined;}return $.ajax({url:url,type:'GET',data:data,success:cb});};\n"
            "$.getJSON=function(url,cb){return $.get(url,cb);};\n"
            "$.each=function(obj,cb){if(Array.isArray(obj)){for(var i=0;i<obj.length;i++)if(cb.call(obj[i],i,obj[i])===false)break;}else if(obj){for(var k in obj)if(cb.call(obj[k],k,obj[k])===false)break;}return obj;};\n"
            "$.extend=function(){var t=arguments[0]||{};for(var i=1;i<arguments.length;i++){var s=arguments[i];if(s)for(var k in s)t[k]=s[k];}return t;};\n"
            "$.trim=function(s){return s==null?'':String(s).trim();};\n"
            "$.isArray=Array.isArray;\n"
            "w.$=w.jQuery=$;\n"
            "})(window,document);\n";
        cached = [NSData dataWithBytes:kShim length:sizeof(kShim) - 1];
    });
    return cached;
}

static NSString *mod_nui_mime_for_path(NSString *path)
{
    NSString *ext = path.pathExtension.lowercaseString;
    if ([ext isEqualToString:@"html"] || [ext isEqualToString:@"htm"]) return @"text/html; charset=utf-8";
    if ([ext isEqualToString:@"js"] || [ext isEqualToString:@"mjs"]) return @"text/javascript; charset=utf-8";
    if ([ext isEqualToString:@"css"]) return @"text/css; charset=utf-8";
    if ([ext isEqualToString:@"json"] || [ext isEqualToString:@"map"]) return @"application/json; charset=utf-8";
    if ([ext isEqualToString:@"svg"]) return @"image/svg+xml";
    if ([ext isEqualToString:@"png"]) return @"image/png";
    if ([ext isEqualToString:@"jpg"] || [ext isEqualToString:@"jpeg"]) return @"image/jpeg";
    if ([ext isEqualToString:@"webp"]) return @"image/webp";
    if ([ext isEqualToString:@"gif"]) return @"image/gif";
    if ([ext isEqualToString:@"ico"]) return @"image/x-icon";
    if ([ext isEqualToString:@"woff2"]) return @"font/woff2";
    if ([ext isEqualToString:@"woff"]) return @"font/woff";
    if ([ext isEqualToString:@"ttf"]) return @"font/ttf";
    if ([ext isEqualToString:@"otf"]) return @"font/otf";
    if ([ext isEqualToString:@"txt"]) return @"text/plain; charset=utf-8";
    if ([ext isEqualToString:@"wav"]) return @"audio/wav";
    if ([ext isEqualToString:@"mp3"]) return @"audio/mpeg";
    if ([ext isEqualToString:@"ogg"]) return @"audio/ogg";
    if ([ext isEqualToString:@"mp4"]) return @"video/mp4";
    if ([ext isEqualToString:@"webm"]) return @"video/webm";
    if ([ext isEqualToString:@"wasm"]) return @"application/wasm";
    return @"application/octet-stream";
}

@interface WinMacModNuiSite : NSObject
@property (nonatomic, strong) NSMutableDictionary<NSString *, NSData *> *files;
@property (nonatomic, strong) NSMutableDictionary<NSString *, NSData *> *filesLower;
@property (nonatomic, copy) NSString *csp;
@property (nonatomic, assign) BOOL jquery;
@property (nonatomic, assign) size_t totalBytes;
@end

@implementation WinMacModNuiSite
- (instancetype)init
{
    if ((self = [super init])) {
        _files = [NSMutableDictionary dictionary];
        _filesLower = [NSMutableDictionary dictionary];
    }
    return self;
}
@end

static os_unfair_lock mod_nui_sites_lock = OS_UNFAIR_LOCK_INIT;
static NSMutableDictionary<NSString *, WinMacModNuiSite *> *mod_nui_sites;

static int mod_nui_host_valid(NSString *host)
{
    if (!host || host.length == 0 || host.length > 128) return 0;
    for (NSUInteger i = 0; i < host.length; i++) {
        unichar c = [host characterAtIndex:i];
        int ok = (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-' || c == '.';
        if (!ok) return 0;
    }
    return 1;
}

static NSString *mod_nui_normalize_rel_path(NSString *raw)
{
    if (!raw || raw.length == 0) return @"index.html";
    NSString *p = raw;
    while ([p hasPrefix:@"/"]) p = [p substringFromIndex:1];
    if (p.length == 0) return @"index.html";
    if (p.length > 240) return nil;
    NSArray<NSString *> *parts = [p componentsSeparatedByString:@"/"];
    for (NSString *seg in parts) {
        if (seg.length == 0 || [seg isEqualToString:@"."] || [seg isEqualToString:@".."]) {
            return nil;
        }
    }
    return p;
}

static void mod_nui_sites_clear(void)
{
    os_unfair_lock_lock(&mod_nui_sites_lock);
    [mod_nui_sites removeAllObjects];
    os_unfair_lock_unlock(&mod_nui_sites_lock);
}

@interface WinMacModNuiSchemeHandler : NSObject <WKURLSchemeHandler>
@end

@implementation WinMacModNuiSchemeHandler
- (void)webView:(WKWebView *)webView startURLSchemeTask:(id<WKURLSchemeTask>)task
{
    (void)webView;
    NSURL *url = task.request.URL;
    NSString *host = url.host.lowercaseString ?: @"";
    NSString *rel = mod_nui_normalize_rel_path(url.path);

    NSData *body = nil;
    NSString *csp = nil;
    if (rel && [task.request.HTTPMethod isEqualToString:@"GET"]) {
        os_unfair_lock_lock(&mod_nui_sites_lock);
        WinMacModNuiSite *site = mod_nui_sites[host];
        if (site) {
            csp = site.csp;
            body = site.files[rel];
            if (!body) body = site.filesLower[rel.lowercaseString];
            if (!body && site.jquery && [rel isEqualToString:@".sixm/jquery.js"]) {
                body = mod_nui_jquery_shim_data();
            }
        }
        os_unfair_lock_unlock(&mod_nui_sites_lock);
    }

    NSInteger status = body ? 200 : 404;
    NSData *payload = body ?: [@"not found" dataUsingEncoding:NSUTF8StringEncoding];
    NSString *mime = body ? mod_nui_mime_for_path(rel) : @"text/plain; charset=utf-8";
    NSMutableDictionary<NSString *, NSString *> *headers = [NSMutableDictionary dictionaryWithDictionary:@{
        @"Content-Type": mime,
        @"Content-Length": [NSString stringWithFormat:@"%lu", (unsigned long)payload.length],
        @"Cache-Control": @"no-store",
        @"X-Content-Type-Options": @"nosniff",
        @"Referrer-Policy": @"no-referrer",
    }];
    if (csp.length > 0) {
        headers[@"Content-Security-Policy"] = csp;
    }
    NSHTTPURLResponse *resp = [[NSHTTPURLResponse alloc] initWithURL:url
                                                          statusCode:status
                                                         HTTPVersion:@"HTTP/1.1"
                                                        headerFields:headers];
    [task didReceiveResponse:resp];
    [task didReceiveData:payload];
    [task didFinish];
}

- (void)webView:(WKWebView *)webView stopURLSchemeTask:(id<WKURLSchemeTask>)task
{
    (void)webView;
    (void)task;
}
@end

@interface WinMacModNuiHandler : NSObject <WKScriptMessageHandler>
@end

@implementation WinMacModNuiHandler
- (void)userContentController:(WKUserContentController *)userContentController
      didReceiveScriptMessage:(WKScriptMessage *)message
{
    (void)userContentController;
    // Security: reject messages from untrusted sandboxed resource iframes.
    if (!message.frameInfo.isMainFrame) return;
    id body = message.body;
    NSString *str = nil;
    if ([body isKindOfClass:[NSString class]]) {
        str = (NSString *)body;
    } else if ([NSJSONSerialization isValidJSONObject:body]) {
        NSData *json = [NSJSONSerialization dataWithJSONObject:body options:0 error:nil];
        if (json) str = [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding];
    } else if (body) {
        str = [body description];
    }
    if (!str) return;
    NSData *utf8 = [str dataUsingEncoding:NSUTF8StringEncoding];
    if (utf8.length > 0) {
        mod_nui_rx_push((const char *)utf8.bytes, utf8.length);
    }
}
@end

static int mod_nui_stage_mode;

@interface WinMacModNuiNavDelegate : NSObject <WKNavigationDelegate, WKUIDelegate>
@end

@implementation WinMacModNuiNavDelegate
- (void)webView:(WKWebView *)webView
    decidePolicyForNavigationAction:(WKNavigationAction *)navigationAction
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decisionHandler
{
    (void)webView;
    NSURL *url = navigationAction.request.URL;
    NSString *scheme = url.scheme.lowercaseString ?: @"";
    BOOL isMain = navigationAction.targetFrame ? navigationAction.targetFrame.isMainFrame : YES;
    if (isMain) {
        BOOL ok = ([scheme isEqualToString:@"fdsnui"] && [url.host.lowercaseString hasPrefix:@"stage-"])
            || [url.absoluteString.lowercaseString isEqualToString:@"about:blank"];
        decisionHandler(ok ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
    } else {
        BOOL ok = [scheme isEqualToString:@"fdsnui"]
            || [scheme isEqualToString:@"about"]
            || [scheme isEqualToString:@"blob"]
            || [scheme isEqualToString:@"https"];
        decisionHandler(ok ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
    }
}

- (WKWebView *)webView:(WKWebView *)webView
    createWebViewWithConfiguration:(WKWebViewConfiguration *)configuration
               forNavigationAction:(WKNavigationAction *)navigationAction
                    windowFeatures:(WKWindowFeatures *)windowFeatures
{
    (void)webView;
    (void)configuration;
    (void)navigationAction;
    (void)windowFeatures;
    return nil;
}

- (void)webViewWebContentProcessDidTerminate:(WKWebView *)webView
{
    (void)webView;
    fprintf(stderr, "winmac_metal: nui_webview webcontent terminated\n");
    static const char kCrashed[] = "{\"op\":\"stage_crashed\"}";
    mod_nui_rx_push(kCrashed, sizeof(kCrashed) - 1);
}

- (void)webView:(WKWebView *)webView didFailNavigation:(WKNavigation *)navigation withError:(NSError *)error
{
    (void)webView; (void)navigation;
    fprintf(stderr, "winmac_metal: nui_webview nav_failed code=%ld domain=%s\n",
            (long)error.code, error.domain ? error.domain.UTF8String : "unknown");
}

- (void)webView:(WKWebView *)webView didFailProvisionalNavigation:(WKNavigation *)navigation withError:(NSError *)error
{
    (void)webView; (void)navigation;
    fprintf(stderr, "winmac_metal: nui_webview prov_nav_failed code=%ld domain=%s\n",
            (long)error.code, error.domain ? error.domain.UTF8String : "unknown");
}

- (void)webView:(WKWebView *)webView
    runJavaScriptAlertPanelWithMessage:(NSString *)message
                      initiatedByFrame:(WKFrameInfo *)frame
                     completionHandler:(void (^)(void))completionHandler
{
    (void)webView; (void)message; (void)frame;
    completionHandler();
}

- (void)webView:(WKWebView *)webView
    runJavaScriptConfirmPanelWithMessage:(NSString *)message
                        initiatedByFrame:(WKFrameInfo *)frame
                       completionHandler:(void (^)(BOOL))completionHandler
{
    (void)webView; (void)message; (void)frame;
    completionHandler(NO);
}

- (void)webView:(WKWebView *)webView
    runJavaScriptTextInputPanelWithPrompt:(NSString *)prompt
                              defaultText:(NSString *)defaultText
                         initiatedByFrame:(WKFrameInfo *)frame
                        completionHandler:(void (^)(NSString *))completionHandler
{
    (void)webView; (void)prompt; (void)defaultText; (void)frame;
    completionHandler(nil);
}
@end

static WinMacModWebView *mod_nui_webview;
static WinMacModNuiHandler *mod_nui_handler;
static WinMacModNuiSchemeHandler *mod_nui_scheme_handler;
static WinMacModNuiNavDelegate *mod_nui_nav_delegate;
static void mod_nui_restore_first_responder_main(NSWindow *w)
{
    if (!w || !mod_nui_webview) return;
    NSResponder *fr = w.firstResponder;
    if (fr == mod_nui_webview
        || ([fr isKindOfClass:[NSView class]] && [(NSView *)fr isDescendantOf:mod_nui_webview])) {
        [w makeFirstResponder:w.contentView];
    }
}

static void mod_nui_panic_release_main(NSWindow *gw)
{
    atomic_store_explicit(&mod_nui_focus_bits, 0, memory_order_release);
    if (mod_nui_webview) {
        mod_nui_webview.fdsInteractive = NO;
        mod_nui_restore_first_responder_main(gw ?: mod_nui_webview.window);
    }
    static const char kRelease[] = "{\"op\":\"release_focus\"}";
    mod_nui_rx_push(kRelease, sizeof(kRelease) - 1);
}

static void mod_nui_teardown_webview_main(void)
{
    if (mod_nui_webview) {
        mod_nui_restore_first_responder_main(mod_nui_webview.window);
        mod_nui_webview.navigationDelegate = nil;
        mod_nui_webview.UIDelegate = nil;
        [mod_nui_webview.configuration.userContentController removeScriptMessageHandlerForName:@"fdsMod"];
        [mod_nui_webview.configuration.userContentController removeAllUserScripts];
        [mod_nui_webview stopLoading];
        [mod_nui_webview removeFromSuperview];
        mod_nui_webview = nil;
    }
    mod_nui_handler = nil;
    mod_nui_scheme_handler = nil;
    mod_nui_nav_delegate = nil;
    mod_nui_stage_mode = 0;
    atomic_store_explicit(&mod_nui_focus_bits, 0, memory_order_release);
}

static WinMacModWebView *mod_nui_create_webview_main(NSString *bridgeScript, BOOL stageMode, BOOL startHidden)
{
    NSView *mv = (__bridge NSView *)metal_view;
    NSWindow *win = [mv isKindOfClass:[NSView class]] ? mv.window : mouse_window;
    NSView *cv = win ? win.contentView : nil;
    if (!cv) {
        fprintf(stderr, "winmac_metal: nui_webview create skipped (no contentView)\n");
        return nil;
    }

    mod_nui_teardown_webview_main();
    mod_nui_stage_mode = stageMode ? 1 : 0;

    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new];
    cfg.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];
    cfg.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeNone;
    mod_nui_scheme_handler = [WinMacModNuiSchemeHandler new];
    [cfg setURLSchemeHandler:mod_nui_scheme_handler forURLScheme:@"fdsnui"];

    WKUserContentController *ucc = [WKUserContentController new];
    mod_nui_handler = [WinMacModNuiHandler new];
    [ucc addScriptMessageHandler:mod_nui_handler name:@"fdsMod"];
    NSString *shim = @"window.fdsMod = { send: function(msg) {"
                     @" window.webkit.messageHandlers.fdsMod.postMessage(msg); } };";
    WKUserScript *shimScript = [[WKUserScript alloc] initWithSource:shim
                                                      injectionTime:WKUserScriptInjectionTimeAtDocumentStart
                                                   forMainFrameOnly:YES];
    [ucc addUserScript:shimScript];
    if (bridgeScript.length > 0) {
        WKUserScript *bs = [[WKUserScript alloc] initWithSource:bridgeScript
                                                  injectionTime:WKUserScriptInjectionTimeAtDocumentStart
                                               forMainFrameOnly:NO];
        [ucc addUserScript:bs];
    }
    cfg.userContentController = ucc;

    // Never set `cv.wantsLayer = YES` on winemac's WineContentView — mutating
    // its layer-backing state breaks sibling compositing with WineMetalView.
    // Setting `wv.layer.zPosition = 1000.0` alone keeps `wv.layer` strictly
    // above `WineMetalView`'s `CAMetalLayer` (z=0) in their shared NSViewBackingLayer.
    WinMacModWebView *wv = [[WinMacModWebView alloc] initWithFrame:cv.bounds configuration:cfg];
    wv.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    wv.fdsInteractive = NO;
    wv.hidden = startHidden;
    mod_nui_nav_delegate = [WinMacModNuiNavDelegate new];
    wv.navigationDelegate = mod_nui_nav_delegate;
    wv.UIDelegate = mod_nui_nav_delegate;
    [wv setValue:@NO forKey:@"drawsBackground"];
    wv.underPageBackgroundColor = [NSColor clearColor];
    wv.wantsLayer = YES;
    if (wv.layer) {
        wv.layer.backgroundColor = [NSColor clearColor].CGColor;
        wv.layer.zPosition = 1000.0;
    }
    [cv addSubview:wv positioned:NSWindowAbove relativeTo:nil];
    mod_nui_webview = wv;
    fprintf(stderr, "winmac_metal: nui_webview created stage=%d hidden=%d frame=%.0fx%.0f subviews=%lu z=%.0f\n",
            mod_nui_stage_mode, startHidden ? 1 : 0, cv.bounds.size.width, cv.bounds.size.height,
            (unsigned long)cv.subviews.count, wv.layer ? wv.layer.zPosition : -1.0);
    return wv;
}

// Keeps the WKWebView pinned above winemac's WineMetalView across Cmd-Tab,
// fullscreen transitions, and resizes, and restores keyboard firstResponder
// when returning to the game window.
static void mod_nui_sync_layout_main(NSWindow *gw)
{
    WinMacModWebView *wv = mod_nui_webview;
    if (!wv) return;
    NSView *mv = (__bridge NSView *)metal_view;
    NSWindow *win = gw ?: ([mv isKindOfClass:[NSView class]] ? mv.window : mouse_window);
    NSView *cv = win ? win.contentView : nil;
    if (!cv) return;

    if (wv.superview != cv || cv.subviews.lastObject != wv) {
        [cv addSubview:wv positioned:NSWindowAbove relativeTo:nil];
        fprintf(stderr, "winmac_metal: nui_webview re-raised subviews=%lu\n",
                (unsigned long)cv.subviews.count);
    }
    if (!NSEqualRects(wv.frame, cv.bounds)) {
        wv.frame = cv.bounds;
    }
    if (wv.layer) {
        if (wv.layer.zPosition < 1000.0) wv.layer.zPosition = 1000.0;
        wv.layer.backgroundColor = [NSColor clearColor].CGColor;
    }
    if (!wv.hidden) {
        [wv setNeedsDisplay:YES];
        if (win && win.isKeyWindow && NSApp.isActive) {
            uint32_t nbits = atomic_load_explicit(&mod_nui_focus_bits, memory_order_acquire);
            BOOL wantCursor = ((nbits & MOD_NUI_FOCUS_CURSOR) != 0);
            BOOL wantKey = ((nbits & MOD_NUI_FOCUS_KEYBOARD) != 0);
            wv.fdsInteractive = wantCursor;
            if (wantKey) {
                NSResponder *fr = win.firstResponder;
                BOOL inside = (fr == wv)
                    || ([fr isKindOfClass:[NSView class]] && [(NSView *)fr isDescendantOf:wv]);
                if (!inside) {
                    [win makeFirstResponder:wv];
                }
            }
        }
    }
}

// Re-syncs immediately, on the next main runloop turn, and at +60 ms so any
// post-activation WineMetalView reorder by winemac.drv cannot leave NUI behind.
static void mod_nui_schedule_resync_main(NSWindow *gw)
{
    if (!mod_nui_webview) return;
    mod_nui_sync_layout_main(gw);
    __weak NSWindow *weakGw = gw;
    dispatch_async(dispatch_get_main_queue(), ^{
        mod_nui_sync_layout_main(weakGw ?: mouse_window);
    });
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(60 * NSEC_PER_MSEC)),
                   dispatch_get_main_queue(), ^{
        mod_nui_sync_layout_main(weakGw ?: mouse_window);
    });
}

static void mod_nui_destroy_main(void)
{
    mod_nui_teardown_webview_main();
    mod_nui_sites_clear();
}

// 33: Native transparent click-through WKWebView NUI control & JS messaging.
struct mod_nui_args {
    u64 action;
    u64 ptr;
    u64 len;
    u64 ptr2;
    u64 len2;
    u64 flags;
    u64 out_len;
    u64 ok;
};

static NSString *mod_nui_copy_str(u64 ptr, u64 len, size_t max_len)
{
    if (!ptr || len == 0 || len > max_len) return nil;
    return [[NSString alloc] initWithBytes:(const void *)(uintptr_t)ptr
                                    length:(NSUInteger)len
                                  encoding:NSUTF8StringEncoding];
}

static NTSTATUS web_call(void *p)
{
    struct mod_nui_args *a = p;
    a->ok = 0;
    a->out_len = 0;
    @autoreleasepool {
        switch (a->action) {
        case MOD_NUI_ACT_SET_VISIBLE: {
            BOOL vis = a->flags != 0;
            if (!vis) {
                atomic_store_explicit(&mod_nui_focus_bits, 0, memory_order_release);
            }
            dispatch_async(dispatch_get_main_queue(), ^{
                if (mod_nui_webview) {
                    mod_nui_webview.hidden = !vis;
                    if (!vis) {
                        mod_nui_webview.fdsInteractive = NO;
                        mod_nui_restore_first_responder_main(mod_nui_webview.window);
                    } else {
                        mod_nui_sync_layout_main(mod_nui_webview.window);
                    }
                }
            });
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_SET_FOCUS: {
            uint32_t bits = (uint32_t)(a->flags & (MOD_NUI_FOCUS_CURSOR | MOD_NUI_FOCUS_KEYBOARD));
            BOOL cursor = (bits & MOD_NUI_FOCUS_CURSOR) != 0;
            BOOL keyboard = (bits & MOD_NUI_FOCUS_KEYBOARD) != 0;
            atomic_store_explicit(&mod_nui_focus_bits, bits, memory_order_release);
            dispatch_async(dispatch_get_main_queue(), ^{
                // The mouse look comes back when the page lets go of the cursor.
                static int look;
                if (cursor && mouse_captured) { look = 1; set_mouse_captured_main(0); }
                else if (!cursor && look) {
                    look = 0;
                    if (mouse_window && mouse_window.isKeyWindow && NSApp.isActive) set_mouse_captured_main(1);
                }
                if (mod_nui_webview) {
                    mod_nui_webview.fdsInteractive = cursor;
                    NSWindow *w = mod_nui_webview.window;
                    if (cursor || keyboard) {
                        mod_nui_sync_layout_main(w);
                    }
                    if (w) {
                        if (keyboard) {
                            [w makeFirstResponder:mod_nui_webview];
                        } else {
                            mod_nui_restore_first_responder_main(w);
                        }
                    }
                }
            });
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_SITE_BEGIN: {
            NSString *host = mod_nui_copy_str(a->ptr, a->len, 128);
            if (!host) return 0;
            host = host.lowercaseString;
            if (!mod_nui_host_valid(host)) return 0;
            NSString *csp = nil;
            if (a->ptr2 && a->len2 > 0) {
                csp = mod_nui_copy_str(a->ptr2, a->len2, 8192);
                if (!csp) return 0;
            }
            WinMacModNuiSite *site = [WinMacModNuiSite new];
            site.csp = csp ?: @"";
            site.jquery = (a->flags & 1ull) != 0;
            os_unfair_lock_lock(&mod_nui_sites_lock);
            if (!mod_nui_sites) mod_nui_sites = [NSMutableDictionary dictionary];
            if (!mod_nui_sites[host] && mod_nui_sites.count >= MOD_NUI_MAX_SITES) {
                os_unfair_lock_unlock(&mod_nui_sites_lock);
                return 0;
            }
            mod_nui_sites[host] = site;
            os_unfair_lock_unlock(&mod_nui_sites_lock);
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_SITE_PUT_FILE: {
            if (!a->ptr || a->len == 0 || a->len > 4096) return 0;
            if (a->len2 > 8u * 1024u * 1024u) return 0;
            if (a->len2 > 0 && !a->ptr2) return 0;
            const char *spec = (const char *)(uintptr_t)a->ptr;
            const char *nul = memchr(spec, '\0', (size_t)a->len);
            if (!nul || nul == spec) return 0;
            size_t host_len = (size_t)(nul - spec);
            size_t path_len = (size_t)a->len - host_len - 1;
            if (path_len == 0) return 0;
            NSString *host = [[[NSString alloc] initWithBytes:spec length:host_len encoding:NSUTF8StringEncoding] lowercaseString];
            NSString *rawPath = [[NSString alloc] initWithBytes:nul + 1 length:path_len encoding:NSUTF8StringEncoding];
            if (!mod_nui_host_valid(host) || !rawPath) return 0;
            NSString *rel = mod_nui_normalize_rel_path(rawPath);
            if (!rel) return 0;
            NSData *data = a->len2 > 0
                ? [NSData dataWithBytes:(const void *)(uintptr_t)a->ptr2 length:(NSUInteger)a->len2]
                : [NSData data];
            os_unfair_lock_lock(&mod_nui_sites_lock);
            WinMacModNuiSite *site = mod_nui_sites[host];
            if (!site) {
                os_unfair_lock_unlock(&mod_nui_sites_lock);
                return 0;
            }
            NSData *prev = site.files[rel];
            size_t nextTotal = site.totalBytes - prev.length + data.length;
            if (nextTotal > MOD_NUI_MAX_SITE_BYTES) {
                os_unfair_lock_unlock(&mod_nui_sites_lock);
                return 0;
            }
            site.totalBytes = nextTotal;
            site.files[rel] = data;
            site.filesLower[rel.lowercaseString] = data;
            os_unfair_lock_unlock(&mod_nui_sites_lock);
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_SITE_REMOVE: {
            if (!a->ptr || a->len == 0) {
                mod_nui_sites_clear();
                a->ok = 1;
                return 0;
            }
            NSString *host = mod_nui_copy_str(a->ptr, a->len, 128);
            if (!host) return 0;
            os_unfair_lock_lock(&mod_nui_sites_lock);
            [mod_nui_sites removeObjectForKey:host.lowercaseString];
            os_unfair_lock_unlock(&mod_nui_sites_lock);
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_STAGE_START: {
            NSString *urlStr = mod_nui_copy_str(a->ptr, a->len, 4096);
            if (!urlStr) return 0;
            NSURL *url = [NSURL URLWithString:urlStr];
            if (!url || ![url.scheme.lowercaseString isEqualToString:@"fdsnui"]
                || ![url.host.lowercaseString hasPrefix:@"stage-"]) {
                return 0;
            }
            NSString *bridgeJs = nil;
            if (a->ptr2 && a->len2 > 0) {
                bridgeJs = mod_nui_copy_str(a->ptr2, a->len2, 256u * 1024u);
                if (!bridgeJs) return 0;
            }
            BOOL startHidden = (a->flags & 1ull) != 0;
            dispatch_async(dispatch_get_main_queue(), ^{
                WinMacModWebView *wv = mod_nui_create_webview_main(bridgeJs, YES, startHidden);
                if (!wv) return;
                [wv loadRequest:[NSURLRequest requestWithURL:url]];
            });
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_EVAL_JS: {
            NSString *js = mod_nui_copy_str(a->ptr, a->len, 4u * 1024u * 1024u);
            if (!js) return 0;
            dispatch_async(dispatch_get_main_queue(), ^{
                if (mod_nui_webview) {
                    [mod_nui_webview evaluateJavaScript:js completionHandler:nil];
                }
            });
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_POLL_MESSAGE: {
            if (!a->ptr || a->len == 0) return 0;
            os_unfair_lock_lock(&mod_nui_rx_lock);
            if (mod_nui_rx_count == 0) {
                os_unfair_lock_unlock(&mod_nui_rx_lock);
                a->ok = 1;
                a->out_len = 0;
                return 0;
            }
            char *msg = mod_nui_rx_buf[mod_nui_rx_head];
            uint32_t mlen = mod_nui_rx_len[mod_nui_rx_head];
            mod_nui_rx_buf[mod_nui_rx_head] = NULL;
            mod_nui_rx_len[mod_nui_rx_head] = 0;
            mod_nui_rx_head = (mod_nui_rx_head + 1) % MOD_NUI_RING_CAP;
            mod_nui_rx_count--;
            os_unfair_lock_unlock(&mod_nui_rx_lock);
            uint32_t copy_len = mlen < (uint32_t)a->len ? mlen : (uint32_t)a->len;
            if (msg && copy_len > 0) {
                memcpy((void *)(uintptr_t)a->ptr, msg, copy_len);
            }
            free(msg);
            a->out_len = (u64)copy_len;
            a->ok = 1;
            return 0;
        }
        case MOD_NUI_ACT_DESTROY: {
            mod_nui_rx_clear();
            mod_nui_sites_clear();
            atomic_store_explicit(&mod_nui_focus_bits, 0, memory_order_release);
            dispatch_async(dispatch_get_main_queue(), ^{
                mod_nui_destroy_main();
            });
            a->ok = 1;
            return 0;
        }
        default:
            return 0;
        }
    }
}


static int web_has_focus(void)
{
    return atomic_load_explicit(&mod_nui_focus_bits, memory_order_acquire) != 0;
}

static int web_wants_cursor(void)
{
    return (atomic_load_explicit(&mod_nui_focus_bits, memory_order_acquire) & MOD_NUI_FOCUS_CURSOR) != 0;
}

// Esc held for a second takes the controls back from a page that keeps them; a tap goes to the page.
static void web_note_esc_main(int down)
{
    static uint64_t turn;
    uint64_t now = ++turn;
    if (!down || !web_has_focus()) return;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        if (turn == now && web_has_focus()) mod_nui_panic_release_main(mouse_window);
    });
}
