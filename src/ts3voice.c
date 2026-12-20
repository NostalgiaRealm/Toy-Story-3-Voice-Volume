/*
 * Toy Story 3: The Video Game (PC, 2010) - Voice Volume mod
 *
 * Adds a "Voice Volume" slider under Music Volume / Sound Effect Volume in
 * Options > Sound Settings, using the game's own slider widget.
 *
 *  - Voice slider drives only the FMOD "sfx/dialog" category (all voice lines).
 *  - Sound Effect slider no longer also scales the voices (the original game
 *    applied it up to three times to dialogue: parent category, dialog
 *    category and per-line volume).
 *  - Voice slider range 0..100% = 0..1.667x the original full voice level;
 *    the default 75% position = 1.25x (original voice level +25%).
 *  - New default Music / Sound Effect volume = 75% (was 100%); existing saves
 *    that still have the old 100%/100% defaults are lowered to 75% once.
 *
 * Loaded as an .asi plugin by Ultimate ASI Loader (dinput8.dll).
 * Target: Game-TS3.exe 1.0 (PE timestamp 0x4BF4A2ED). Every patch site is
 * byte-verified first; on any mismatch the mod patches nothing and logs why.
 *
 * Build: i686-w64-mingw32-gcc (see build.sh)
 */
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <math.h>

#define MOD_VERSION "1.1.1"
#define VOICE_KEY   "TS3VV_Scn_VoiceVolume"
#define VOICE_MAX   (5.0f / 3.0f)   /* slider 100% -> 1.667x, 75% -> 1.25x */
#define NEW_DEFAULT 0.75f           /* new default Music / SFX level       */

/* ------------------------------------------------------------------ */
/* Game addresses (Game-TS3.exe 1.0, image base 0x400000, no ASLR)     */
/* ------------------------------------------------------------------ */
#define A_AUDIOMGR_PTR      0x01284A1Cu  /* CAudioManager*                        */
#define A_CAT_SETVOLUME     0x007A8020u  /* AudioCategory::SetVolume(float)        */
#define A_DIALOG_DUCK       0x00B03870u  /* float f(x) = SFXvol*x (dialog players)  */
#define A_DLG_LOAD_1        0x00CE1A44u  /* movss xmm0,[ecx+0x474] -> DIALOG       */
#define A_DLG_LOAD_2        0x00CE1BA4u  /* movss xmm0,[edx+0x474] -> DIALOG       */
#define A_DLG_LOAD_3        0x00CE1D73u  /* movss xmm0,[edx+0x474] -> DIALOG       */
#define A_CONST_ONE         0x011033E4u  /* float 1.0f in .rdata                   */
#define A_SND_ADDITEM_CALL  0x0056D830u  /* call BaseMenu::AddItem (Sound slider)  */
#define A_ADDITEM           0x005864C0u
#define A_SND_SETINIT_CALL  0x0056D93Cu  /* call BaseMenuPC::SetSlider(1, sound)   */
#define A_SETSLIDER         0x0059EB30u
#define A_SND_VTABLE        0x010A3644u  /* ScreenSoundSettings vtable (.rdata)     */
#define A_SND_ONEXIT        0x0056D950u  /* vtable +0x90: leave screen             */
#define A_SND_TICK          0x0056DCB0u  /* vtable +0xD0: per-frame update         */
#define A_SND_ATTACH_THUNK  0x0056DA90u  /* jmp ScreenSoundSettings::AttachPCSliders */
#define A_SND_ATTACH        0x012D1750u  /* attaches PC slider widgets to rows 0,1.
                                          * Lies in the SecuROM section of the retail
                                          * exe (encrypted on disk), so it is only
                                          * called, never byte-checked: the thunk
                                          * signature below pins the jump target. */
#define A_MENU_GETROW       0x00585630u  /* BaseMenu::GetItemButton(idx, 0)       */
#define A_PC_ATTACHSLIDER   0x0059EE60u  /* BaseMenuPC::AttachSlider(button, idx)  */
#define A_LOCALIZE          0x00B02CF0u  /* Localizer::Get(key, flag)              */
#define A_DEF_SFX_LOAD      0x00CC2863u  /* CGameSettings::Reset: sound = 1.0      */
#define A_DEF_MUS_LOAD      0x00CC2873u  /* CGameSettings::Reset: music = 1.0      */
#define A_APPLY_SETTINGS    0x00CC2C30u  /* CGameSettings::Apply(flags)            */
#define A_RENDERER_PTR      0x012891CCu  /* -> +0xC display device                 */
#define A_APPLY_DEV         0x00CC2C5Cu  /* in Apply: mov eax,[0x12891CC]; mov ecx,[eax+0xC] */
#define A_DEV_MODELIST_FN   0x007DBC8Au  /* mov eax,[eax+0x214] (mode list)        */

/* AudioManager category slots: +0x29C + 4*i */
enum { CAT_MASTER, CAT_SFX, CAT_DIALOG, CAT_SFX2D, CAT_SFX3D, CAT_MUSIC };
/* AudioCategory wrapper: +4 FMOD::EventCategory*, +0x14 volume, +0x18 factor */

/* ------------------------------------------------------------------ */
/* FMOD Ex 4.28 C API (stdcall)                                        */
/* ------------------------------------------------------------------ */
typedef int FMOD_RESULT;
typedef struct { void *instance; void *plugindata; unsigned short speakermask; } FMOD_DSP_STATE;
typedef FMOD_RESULT (__stdcall *DSP_CB)(FMOD_DSP_STATE *);
typedef FMOD_RESULT (__stdcall *DSP_READ_CB)(FMOD_DSP_STATE *, float *, float *, unsigned int, int, int);
typedef struct {
    char name[32];
    unsigned int version;
    int channels;
    DSP_CB create, release, reset;
    DSP_READ_CB read;
    void *setposition;
    int numparameters;
    void *paramdesc, *setparameter, *getparameter, *config;
    int configwidth, configheight;
    void *userdata;
} FMOD_DSP_DESCRIPTION;

typedef FMOD_RESULT (__stdcall *pEC_GetNumCategories)(void *cat, int *n);
typedef FMOD_RESULT (__stdcall *pEC_GetCategoryByIndex)(void *cat, int i, void **out);
typedef FMOD_RESULT (__stdcall *pEC_SetVolume)(void *cat, float v);
typedef FMOD_RESULT (__stdcall *pEC_GetChannelGroup)(void *cat, void **cg);
typedef FMOD_RESULT (__stdcall *pCG_GetSystemObject)(void *cg, void **sys);
typedef FMOD_RESULT (__stdcall *pSys_CreateDSP)(void *sys, FMOD_DSP_DESCRIPTION *d, void **dsp);
typedef FMOD_RESULT (__stdcall *pCG_AddDSP)(void *cg, void *dsp, void **conn);

static pEC_GetNumCategories   fEC_GetNumCategories;
static pEC_GetCategoryByIndex fEC_GetCategoryByIndex;
static pEC_SetVolume          fEC_SetVolume;
static pEC_GetChannelGroup    fEC_GetChannelGroup;
static pCG_GetSystemObject    fCG_GetSystemObject;
static pSys_CreateDSP         fSys_CreateDSP;
static pCG_AddDSP             fCG_AddDSP;

/* ------------------------------------------------------------------ */
/* State                                                               */
/* ------------------------------------------------------------------ */
static HMODULE g_self;
static char    g_iniPath[MAX_PATH], g_logPath[MAX_PATH];
static float   g_voicePos  = 0.75f;          /* slider position 0..1          */
static volatile float g_voiceGain = 0.75f * VOICE_MAX;
static float   g_sfxLevel  = 1.0f;           /* game's requested SFX level    */
static float   g_dialogK   = 1.0f;           /* game's dialog modulation      */
static float   g_newDefault = NEW_DEFAULT;   /* referenced by patched code    */
static int     g_lowerOnce = 1, g_lowered = 0;
static volatile float g_dspGain = 1.0f;      /* gain of the dialog DSP        */
static int     g_dspState  = 0;              /* 0 untried, 1 ok, -1 failed    */
static int     g_dspTries  = 0;
static void   *g_pcMenu    = NULL;           /* BaseMenuPC of the open screen */
static int     g_active    = 0;              /* Sound Settings screen is open */
static volatile int   g_dirty = 0;
static volatile DWORD g_changeTick = 0;
static int     g_installed = 0;
static int     g_debug     = 0;

#pragma pack(push, 1)
typedef struct { BYTE isSlider, flag; BYTE pad[2]; float step; int value; } SliderState;
#pragma pack(pop)
static SliderState g_voiceState;

static DWORD WINAPI save_thread(LPVOID p);
static void logf_(const char *fmt, ...)
{
    FILE *f = fopen(g_logPath, "a");
    if (!f) return;
    SYSTEMTIME t; GetLocalTime(&t);
    fprintf(f, "%02d:%02d:%02d ", t.wHour, t.wMinute, t.wSecond);
    va_list ap; va_start(ap, fmt); vfprintf(f, fmt, ap); va_end(ap);
    fputc('\n', f);
    fclose(f);
}

/* ------------------------------------------------------------------ */
/* INI                                                                 */
/* ------------------------------------------------------------------ */
static float ini_float(const char *sec, const char *key, float def)
{
    char buf[64], d[32];
    snprintf(d, sizeof d, "%.4f", def);
    GetPrivateProfileStringA(sec, key, d, buf, sizeof buf, g_iniPath);
    float v = (float)atof(buf);
    return v;
}
static void ini_write_int(const char *sec, const char *key, int v)
{
    char b[32]; snprintf(b, sizeof b, "%d", v);
    WritePrivateProfileStringA(sec, key, b, g_iniPath);
}
static void save_ini(void)
{
    char b[32];
    snprintf(b, sizeof b, "%.3f", g_voicePos);
    WritePrivateProfileStringA("VoiceVolume", "Voice", b, g_iniPath);
    ini_write_int("VoiceVolume", "OldDefaultsLowered", g_lowered);
}
static void load_ini(void)
{
    if (GetFileAttributesA(g_iniPath) == INVALID_FILE_ATTRIBUTES) {
        FILE *f = fopen(g_iniPath, "w");
        if (f) {
            fputs("; Toy Story 3 Voice Volume mod " MOD_VERSION "\n"
                  "; Voice = voice slider position 0.0-1.0 (1.0 = 1.667x the original voice level,\n"
                  ";         0.75 = 1.25x, 0.6 = original level). Changed from the in-game slider.\n"
                  "; LowerOldDefaultsOnce = 1: if a save still has the old 100%/100% Music/Sound\n"
                  ";         levels, lower them to 75% once (OldDefaultsLowered records that it happened).\n"
                  "; Debug = 1: log volume changes and voice levels to TS3VoiceVolume.log.\n"
                  "; [Display] is written by the mod: the game's resolution list, for TS3Settings.\n"
                  "[VoiceVolume]\nVoice=0.750\nLowerOldDefaultsOnce=1\nOldDefaultsLowered=0\nDebug=0\n", f);
            fclose(f);
        }
    }
    g_voicePos = ini_float("VoiceVolume", "Voice", 0.75f);
    if (!(g_voicePos >= 0.0f)) g_voicePos = 0.0f;
    if (g_voicePos > 1.0f) g_voicePos = 1.0f;
    g_voiceGain = g_voicePos * VOICE_MAX;
    g_lowerOnce = GetPrivateProfileIntA("VoiceVolume", "LowerOldDefaultsOnce", 1, g_iniPath);
    g_lowered   = GetPrivateProfileIntA("VoiceVolume", "OldDefaultsLowered", 0, g_iniPath);
    g_debug     = GetPrivateProfileIntA("VoiceVolume", "Debug", 0, g_iniPath);
}

/* ------------------------------------------------------------------ */
/* Patching helpers                                                    */
/* ------------------------------------------------------------------ */
static int bytes_equal(DWORD addr, const BYTE *exp, size_t n)
{
    MEMORY_BASIC_INFORMATION mbi;
    if (!VirtualQuery((void *)addr, &mbi, sizeof mbi) || mbi.State != MEM_COMMIT) return 0;
    return memcmp((void *)addr, exp, n) == 0;
}
static void write_code(DWORD addr, const void *data, size_t n)
{
    DWORD old;
    VirtualProtect((void *)addr, n, PAGE_EXECUTE_READWRITE, &old);
    memcpy((void *)addr, data, n);
    VirtualProtect((void *)addr, n, old, &old);
    FlushInstructionCache(GetCurrentProcess(), (void *)addr, n);
}
static void write_ptr(DWORD addr, const void *p)
{
    write_code(addr, &p, 4);
}
static void write_rel(DWORD addr, BYTE op, const void *target)
{
    BYTE b[5]; b[0] = op;
    *(LONG *)(b + 1) = (LONG)((DWORD)target - (addr + 5));
    write_code(addr, b, 5);
}
/* Detour a function whose first `stolen` bytes are position-independent
 * (verified prologue). Returns trampoline that runs the original. */
static void *detour(DWORD addr, size_t stolen, void *hook)
{
    BYTE *t = (BYTE *)VirtualAlloc(NULL, 32, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    if (!t) return NULL;
    memcpy(t, (void *)addr, stolen);
    t[stolen] = 0xE9;
    *(LONG *)(t + stolen + 1) = (LONG)((addr + stolen) - ((DWORD)t + stolen + 5));
    BYTE p[16]; memset(p, 0x90, sizeof p);
    p[0] = 0xE9; *(LONG *)(p + 1) = (LONG)((DWORD)hook - (addr + 5));
    write_code(addr, p, stolen);
    return t;
}

/* ------------------------------------------------------------------ */
/* Game function types (thiscall emulated with fastcall + dummy edx)  */
/* ------------------------------------------------------------------ */
typedef char  (__fastcall *tCatSetVolume)(void *cat, void *edx, float v);
typedef void  (__fastcall *tAddItem)(void *menu, void *edx, const char *label, void *state, int flag);
typedef void  (__fastcall *tSetSlider)(void *pcm, void *edx, int idx, float v);
typedef void  (__fastcall *tOnExit)(void *scr, void *edx);
typedef void  (__fastcall *tTick)(void *scr, void *edx, int a, int b, int c);
typedef const char *(__fastcall *tLocalize)(void *loc, void *edx, const char *key, int flag);
typedef void  (__fastcall *tApply)(void *settings, void *edx, unsigned flags);
typedef void  (__fastcall *tAttach)(void *scr, void *edx);
typedef void *(__fastcall *tGetRow)(void *menu, void *edx, int idx, int b);
typedef void  (__fastcall *tAttachSlider)(void *pcm, void *edx, void *row, int idx);

static tCatSetVolume oCatSetVolume;
static const tOnExit oOnExit = (tOnExit)A_SND_ONEXIT;
static const tTick   oTick   = (tTick)A_SND_TICK;
static tLocalize     oLocalize;
static tApply        oApply;
static const tAddItem   gAddItem   = (tAddItem)A_ADDITEM;
static const tSetSlider gSetSlider = (tSetSlider)A_SETSLIDER;
static const tAttach       gAttach       = (tAttach)A_SND_ATTACH;
static const tGetRow       gGetRow       = (tGetRow)A_MENU_GETROW;
static const tAttachSlider gAttachSlider = (tAttachSlider)A_PC_ATTACHSLIDER;

static BYTE *audio_mgr(void) { return *(BYTE **)A_AUDIOMGR_PTR; }
static BYTE *cat_wrapper(BYTE *mgr, int i) { return *(BYTE **)(mgr + 0x29C + 4 * i); }
#define CAT_FMOD(w)   (*(void **)((w) + 4))
#define CAT_VOL(w)    (*(float *)((w) + 0x14))
#define CAT_FACTOR(w) (*(float *)((w) + 0x18))

/* ------------------------------------------------------------------ */
/* Dialog gain DSP (lets voices go above FMOD's 1.0 category cap)      */
/* ------------------------------------------------------------------ */
static volatile LONG  g_dspCalls;
static volatile float g_dspPeakIn, g_dspPeakOut;
static FMOD_RESULT __stdcall dsp_read(FMOD_DSP_STATE *st, float *in, float *out,
                                      unsigned int len, int inch, int outch)
{
    (void)st;
    const float g = g_dspGain;
    if (inch == outch) {
        unsigned int n = len * (unsigned int)outch;
        for (unsigned int i = 0; i < n; i++) {
            float x = in[i] * g, a = fabsf(x);
            if (a > 0.9f) {                      /* soft limiter above -0.9 dBFS */
                float y = 0.9f + 0.1f * tanhf((a - 0.9f) / 0.1f);
                x = x < 0 ? -y : y;
            }
            out[i] = x;
        }
        if (g_debug) {
            float pi = g_dspPeakIn, po = g_dspPeakOut;
            for (unsigned int i = 0; i < n; i++) {
                float ai = fabsf(in[i]), ao = fabsf(out[i]);
                if (ai > pi) pi = ai;
                if (ao > po) po = ao;
            }
            g_dspPeakIn = pi; g_dspPeakOut = po;
            InterlockedIncrement(&g_dspCalls);
        }
    } else {
        for (unsigned int s = 0; s < len; s++)
            for (int c = 0; c < outch; c++)
                out[s * outch + c] = c < inch ? in[s * inch + c] * g : 0.0f;
    }
    return 0;
}

static void ensure_dialog_dsp(BYTE *dlg)
{
    if (g_dspState != 0 || !fCG_AddDSP || !dlg || !CAT_FMOD(dlg)) return;
    if (++g_dspTries > 50) { g_dspState = -1; logf_("dialog DSP: giving up"); return; }
    void *cg = NULL, *sys = NULL, *dsp = NULL;
    FMOD_RESULT r = fEC_GetChannelGroup(CAT_FMOD(dlg), &cg);
    if (r || !cg) return;                        /* retry on a later call */
    r = fCG_GetSystemObject(cg, &sys);
    if (r || !sys) { logf_("dialog DSP: GetSystemObject failed %d", r); g_dspState = -1; return; }
    static FMOD_DSP_DESCRIPTION d;
    memset(&d, 0, sizeof d);
    strcpy(d.name, "TS3 Voice Gain");
    d.version = 0x00010000;
    d.channels = 0;
    d.read = dsp_read;
    r = fSys_CreateDSP(sys, &d, &dsp);
    if (r || !dsp) { logf_("dialog DSP: CreateDSP failed %d", r); g_dspState = -1; return; }
    r = fCG_AddDSP(cg, dsp, NULL);
    if (r) { logf_("dialog DSP: AddDSP failed %d", r); g_dspState = -1; return; }
    g_dspGain = VOICE_MAX;
    g_dspState = 1;
    logf_("dialog DSP installed on channel group %p (gain %.3f)", cg, (double)VOICE_MAX);
}

/* Apply the SFX level to every child of the SFX category except dialog. */
static void apply_sfx_children(BYTE *mgr)
{
    BYTE *sfx = cat_wrapper(mgr, CAT_SFX), *dlg = cat_wrapper(mgr, CAT_DIALOG);
    BYTE *s2d = cat_wrapper(mgr, CAT_SFX2D), *s3d = cat_wrapper(mgr, CAT_SFX3D);
    if (!sfx || !CAT_FMOD(sfx) || !fEC_GetNumCategories) return;
    int n = 0;
    if (fEC_GetNumCategories(CAT_FMOD(sfx), &n)) return;
    for (int i = 0; i < n; i++) {
        void *c = NULL;
        if (fEC_GetCategoryByIndex(CAT_FMOD(sfx), i, &c) || !c) continue;
        if (dlg && c == CAT_FMOD(dlg)) continue;
        float v = g_sfxLevel;
        if (s2d && c == CAT_FMOD(s2d))      v *= CAT_VOL(s2d) * CAT_FACTOR(s2d);
        else if (s3d && c == CAT_FMOD(s3d)) v *= CAT_VOL(s3d) * CAT_FACTOR(s3d);
        fEC_SetVolume(c, v);
    }
}

static char __fastcall hk_CatSetVolume(void *cat, void *edx, float v)
{
    BYTE *mgr = audio_mgr();
    BYTE *w = (BYTE *)cat;
    if (!mgr || !w) return oCatSetVolume(cat, edx, v);
    if (w == cat_wrapper(mgr, CAT_SFX)) {
        /* Keep the SFX parent at full so it no longer scales the dialog
         * child; push the level to the other children instead. */
        g_sfxLevel = v;
        static float lastS = -1.0f;
        if (g_debug && v != lastS) { lastS = v; logf_("SFX request %.3f -> SFX parent 1.0, other SFX categories %.3f", (double)v, (double)v); }
        char r = oCatSetVolume(cat, edx, 1.0f);
        CAT_VOL(w) = v;
        apply_sfx_children(mgr);
        return r;
    }
    if (w == cat_wrapper(mgr, CAT_SFX2D) || w == cat_wrapper(mgr, CAT_SFX3D)) {
        char r = oCatSetVolume(cat, edx, v * g_sfxLevel);
        CAT_VOL(w) = v;
        return r;
    }
    if (w == cat_wrapper(mgr, CAT_DIALOG)) {
        /* The game's dialog request is now only its own modulation
         * (1, 0 or a ducking factor); scale it by the voice slider. */
        ensure_dialog_dsp(w);
        g_dialogK = v;
        static float lastD = -1.0f, lastG = -1.0f;
        if (g_debug && (v != lastD || g_voiceGain != lastG)) lastD = v, lastG = g_voiceGain, logf_("DIALOG request %.3f -> category %.3f x DSP %.3f = %.3f", (double)v,
                           (double)(v * g_voiceGain / g_dspGain), (double)g_dspGain, (double)(v * g_voiceGain));
        char r = oCatSetVolume(cat, edx, v * g_voiceGain / g_dspGain);
        CAT_VOL(w) = v;
        return r;
    }
    static float lastM = -1.0f;
    if (g_debug && w == cat_wrapper(mgr, CAT_MUSIC) && v != lastM) { lastM = v; logf_("MUSIC request %.3f", (double)v); }
    return oCatSetVolume(cat, edx, v);
}

static void reapply_dialog(void)
{
    BYTE *mgr = audio_mgr();
    if (mgr && cat_wrapper(mgr, CAT_DIALOG))
        hk_CatSetVolume(cat_wrapper(mgr, CAT_DIALOG), NULL, g_dialogK);
}

/* ------------------------------------------------------------------ */
/* Sound Settings screen                                               */
/* ------------------------------------------------------------------ */
static void __fastcall hk_AddSoundItem(void *menu, void *edx, const char *label, void *state, int flag)
{
    gAddItem(menu, edx, label, state, flag);            /* Sound Effect Volume */
    memset(&g_voiceState, 0, sizeof g_voiceState);       /* same init as the game */
    g_voiceState.isSlider = 1;
    g_voiceState.flag = 0;
    g_voiceState.step = 1.0f;
    g_voiceState.value = 0;
    gAddItem(menu, edx, VOICE_KEY, &g_voiceState, 0);   /* Voice Volume */
}

/* The game attaches its PC slider widget (bar + knob) to rows 0 and 1 only;
 * attach the same widget to the new row 2. */
static void __fastcall hk_AttachSliders(void *scr, void *edx)
{
    gAttach(scr, edx);
    void *menu = *(void **)((BYTE *)scr + 0x1E0), *pcm = *(void **)((BYTE *)scr + 0x1E4);
    if (!menu || !pcm) return;
    void *row = gGetRow(menu, edx, 2, 0);
    if (row) gAttachSlider(pcm, edx, row, 2);
}

static void __fastcall hk_SetInitialSound(void *pcm, void *edx, int idx, float v)
{
    gSetSlider(pcm, edx, idx, v);
    gSetSlider(pcm, edx, 2, g_voicePos);
    g_pcMenu = pcm;
    g_active = 1;
}

/* BaseMenuPC slot i: slider widget at +0x2D08 + i*0x5D4; value float at
 * widget+0x5CC. */
#define PC_SLOT(pcm, i)   ((BYTE *)(pcm) + 0x2D08 + (i) * 0x5D4)

static void poll_voice_slider(void *scr)
{
    void *pcm = *(void **)((BYTE *)scr + 0x1E4);
    if (!g_active || !pcm || pcm != g_pcMenu) return;
    float p = *(float *)(PC_SLOT(pcm, 2) + 0x5CC);
    if (!(p >= 0.0f)) p = 0.0f;
    if (p > 1.0f) p = 1.0f;
    if (fabsf(p - g_voicePos) > 0.0005f) {
        g_voicePos = p;
        g_voiceGain = p * VOICE_MAX;
        reapply_dialog();
        g_changeTick = GetTickCount();
        g_dirty = 1;
    }
}

/* Sound Settings screen update (vtable +0xD0; the game applies its own
 * sliders here too). Runs on input events, not every frame. */
static void __fastcall hk_Tick(void *scr, void *edx, int a, int b, int c)
{
    oTick(scr, edx, a, b, c);
    poll_voice_slider(scr);
}

static void __fastcall hk_OnExit(void *scr, void *edx)
{
    poll_voice_slider(scr);
    if (g_dirty) {
        g_dirty = 0;
        save_ini();
        logf_("voice slider %.3f (gain %.3f) saved", (double)g_voicePos, (double)g_voiceGain);
    }
    g_active = 0;
    g_pcMenu = NULL;
    oOnExit(scr, edx);
}

/* ------------------------------------------------------------------ */
/* Label text                                                          */
/* ------------------------------------------------------------------ */
static const struct { const char *music, *voice; } k_labels[] = {
    { "Music Volume",                                     "Voice Volume" },
    { "Volume muziek",                                    "Volume stemmen" },
    { "Musiklautst\xC3\xA4rke",                           "Sprachlautst\xC3\xA4rke" },
    { "Volume musique",                                   "Volume voix" },
    { "Volume musica",                                    "Volume voci" },
    { "Volumen de la m\xC3\xBAsica",                      "Volumen de las voces" },
    { "Volume da M\xC3\xBAsica",                          "Volume das Vozes" },
    { "Lydstyrke for musik",                              "Lydstyrke for stemmer" },
    { "Musikkvolum",                                      "Stemmevolum" },
    { "Musikvolym",                                       "R\xC3\xB6stvolym" },
    { "\xC3\x84\xC3\xA4nenvoimakkuus",                    "Puhe\xC3\xA4\xC3\xA4nen voimakkuus" },
    { "G\xC5\x82o\xC5\x9Bno\xC5\x9B\xC4\x87 muzyki",      "G\xC5\x82o\xC5\x9Bno\xC5\x9B\xC4\x87 g\xC5\x82os\xC3\xB3w" },
    { "Hlasitost hudby",                                  "Hlasitost hlas\xC5\xAF" },
    { "\xD0\x93\xD1\x80\xD0\xBE\xD0\xBC\xD0\xBA\xD0\xBE\xD1\x81\xD1\x82\xD1\x8C \xD0\xBC\xD1\x83\xD0\xB7\xD1\x8B\xD0\xBA\xD0\xB8",
      "\xD0\x93\xD1\x80\xD0\xBE\xD0\xBC\xD0\xBA\xD0\xBE\xD1\x81\xD1\x82\xD1\x8C \xD0\xB3\xD0\xBE\xD0\xBB\xD0\xBE\xD1\x81\xD0\xBE\xD0\xB2" },
    { "\xEF\xBB\xA3\xEF\xBA\xB4\xEF\xBA\x98\xEF\xBB\xAE\xEF\xBB\xAF \xEF\xBA\x8D\xEF\xBB\x9F\xEF\xBA\xBC\xEF\xBB\xAE\xEF\xBA\x95 ",
      "\xEF\xBB\xA3\xEF\xBA\xB4\xEF\xBA\x98\xEF\xBB\xAE\xEF\xBB\xAF \xEF\xBA\xBB\xEF\xBB\xAE\xEF\xBA\x95 \xEF\xBA\x8D\xEF\xBB\x9F\xEF\xBA\xA4\xEF\xBB\xAE\xEF\xBA\x8D\xEF\xBA\xAD " },
};

static const char *__fastcall hk_Localize(void *loc, void *edx, const char *key, int flag)
{
    if (key && _stricmp(key, VOICE_KEY) == 0) {
        const char *m = oLocalize(loc, edx, "Win32Wii_Scn_MusicVolume", 1);
        if (m)
            for (size_t i = 0; i < sizeof k_labels / sizeof k_labels[0]; i++)
                if (strcmp(m, k_labels[i].music) == 0) return k_labels[i].voice;
        return "Voice Volume";
    }
    return oLocalize(loc, edx, key, flag);
}

/* ------------------------------------------------------------------ */
/* Settings: lower old 100%/100% defaults once                         */
/* ------------------------------------------------------------------ */
/* Write the game's display-mode list (the Graphic Settings > Resolution
 * entries, in order) to the ini, so external tools can show the real list:
 * the save stores the resolution as an index into this list. */
static void export_modes(int current)
{
    static char last[2048];
    char buf[2048];
    int n = 0, len = 0;
    BYTE *ren = *(BYTE **)A_RENDERER_PTR;
    if (!ren) return;
    BYTE *dev = *(BYTE **)(ren + 0xC);
    if (!dev) return;
    BYTE *list = *(BYTE **)(dev + 0x214);
    if (!list) return;
    int **b = *(int ***)(list + 0xC), **e = *(int ***)(list + 0x10);
    if (!b || e < b || e - b > 256) return;
    buf[0] = 0;
    for (int **it = b; it < e && len < (int)sizeof buf - 24; it++, n++) {
        if (!*it) break;
        len += snprintf(buf + len, sizeof buf - len, "%s%dx%d", n ? "," : "", (*it)[0], (*it)[1]);
    }
    char cur[16];
    snprintf(cur, sizeof cur, "%d", current);
    if (strcmp(buf, last) != 0) {
        strcpy(last, buf);
        WritePrivateProfileStringA("Display", "Modes", buf, g_iniPath);
        logf_("display modes (%d): %s", n, buf);
    }
    WritePrivateProfileStringA("Display", "CurrentModeIndex", cur, g_iniPath);
}

static void __fastcall hk_Apply(void *settings, void *edx, unsigned flags)
{
    if ((flags & 8) && settings && g_lowerOnce && !g_lowered) {
        float *music = (float *)((BYTE *)settings + 8);
        float *sound = (float *)((BYTE *)settings + 0xC);
        if (*music == 1.0f && *sound == 1.0f) {
            *music = NEW_DEFAULT;
            *sound = NEW_DEFAULT;
            *((BYTE *)settings + 0xC244) = 1;            /* settings dirty -> saved */
            g_lowered = 1;
            save_ini();
            logf_("old 100%%/100%% music/sound levels lowered to 75%%");
        } else if (!(*music == NEW_DEFAULT && *sound == NEW_DEFAULT)) {
            g_lowered = 1;                                /* player's own levels: leave them */
            save_ini();
            logf_("music/sound already customised (%.2f/%.2f): left unchanged",
                  (double)*music, (double)*sound);
        }
    }
    oApply(settings, edx, flags);
    if (settings) export_modes(*(int *)((BYTE *)settings + 0x20));
}

/* ------------------------------------------------------------------ */
/* Install                                                             */
/* ------------------------------------------------------------------ */
typedef struct { DWORD addr; const char *hex; } Sig;
static const Sig k_sigs[] = {
    { A_CAT_SETVOLUME,    "558BEC83EC0C894DF48B45F4F30F104508F30F594018" },
    { A_DIALOG_DUCK,      "558BEC51A11C4A28018945FC6A018B4DFCE88AEAC9FFD84D08" },
    { A_DLG_LOAD_1,       "F30F108174040000F30F590564782601F30F5905E4331001" },
    { A_DLG_LOAD_2,       "F30F108274040000F30F5905E4331001" },
    { A_DLG_LOAD_3,       "F30F108274040000F30F5905E4331001" },
    { A_SND_ADDITEM_CALL, "E88B8C0100" },
    { A_SND_ADDITEM_CALL - 0x11, "68B86B0901" },          /* push "Win32Wii_Scn_SoundVolume" */
    { A_SND_SETINIT_CALL, "E8EF1103008BE55DC3" },
    { A_SND_VTABLE + 0x90, "50D95600" },                /* -> 0x0056D950 */
    { A_SND_VTABLE + 0xD0, "B0DC5600" },                /* -> 0x0056DCB0 */
    { A_SND_ATTACH_THUNK, "E9BB3CD600" },
    { A_PC_ATTACHSLIDER,  "558BEC81EC20010000898DE0FEFFFF" },
    { A_APPLY_DEV,        "A1CC9128018B480C" },
    { A_DEV_MODELIST_FN,  "8B8014020000" },
    { A_LOCALIZE,         "558BEC81EC14080000898DECF7FFFF6814AC1001" },
    { A_DEF_SFX_LOAD,     "F30F1005E4331001F30F11410C" },
    { A_DEF_MUS_LOAD,     "F30F1005E4331001F30F114208" },
    { A_APPLY_SETTINGS,   "558BEC81EC94000000898D74FFFFFF" },
};

static int hex2bytes(const char *h, BYTE *out)
{
    int n = 0;
    while (h[0] && h[1]) { unsigned v; sscanf(h, "%2x", &v); out[n++] = (BYTE)v; h += 2; }
    return n;
}

static int signatures_ok(int verbose)
{
    for (size_t i = 0; i < sizeof k_sigs / sizeof k_sigs[0]; i++) {
        BYTE b[64]; int n = hex2bytes(k_sigs[i].hex, b);
        if (!bytes_equal(k_sigs[i].addr, b, n)) {
            if (verbose) logf_("signature mismatch at %08lX", (unsigned long)k_sigs[i].addr);
            return 0;
        }
    }
    return 1;
}

static void resolve_fmod(void)
{
    HMODULE ev = GetModuleHandleA("fmod_event.dll"), ex = GetModuleHandleA("fmodex.dll");
    if (ev) {
        fEC_GetNumCategories   = (pEC_GetNumCategories)GetProcAddress(ev, "_FMOD_EventCategory_GetNumCategories@8");
        fEC_GetCategoryByIndex = (pEC_GetCategoryByIndex)GetProcAddress(ev, "_FMOD_EventCategory_GetCategoryByIndex@12");
        fEC_SetVolume          = (pEC_SetVolume)GetProcAddress(ev, "_FMOD_EventCategory_SetVolume@8");
        fEC_GetChannelGroup    = (pEC_GetChannelGroup)GetProcAddress(ev, "_FMOD_EventCategory_GetChannelGroup@8");
    }
    if (ex) {
        fCG_GetSystemObject = (pCG_GetSystemObject)GetProcAddress(ex, "FMOD_ChannelGroup_GetSystemObject");
        fSys_CreateDSP      = (pSys_CreateDSP)GetProcAddress(ex, "FMOD_System_CreateDSP");
        fCG_AddDSP          = (pCG_AddDSP)GetProcAddress(ex, "FMOD_ChannelGroup_AddDSP");
    }
    if (!fEC_GetNumCategories || !fEC_GetCategoryByIndex || !fEC_SetVolume)
        fEC_GetNumCategories = NULL, logf_("FMOD event API not found: SFX/voice separation disabled");
    if (!fEC_GetChannelGroup || !fCG_GetSystemObject || !fSys_CreateDSP || !fCG_AddDSP)
        fCG_AddDSP = NULL, logf_("FMOD DSP API not found: voice capped at the original full level");
}

static void install(void)
{
    if (g_installed) return;
    g_installed = 1;
    resolve_fmod();

    /* Dialog sources: use 1.0 instead of the SFX level */
    static const BYTE absOne[] = { 0xF3, 0x0F, 0x10, 0x05, 0xE4, 0x33, 0x10, 0x01 };
    write_code(A_DLG_LOAD_1, absOne, sizeof absOne);
    write_code(A_DLG_LOAD_2, absOne, sizeof absOne);
    write_code(A_DLG_LOAD_3, absOne, sizeof absOne);
    /* dialog players: volume = x (was SFX level * x):  fld [esp+4]; ret */
    static const BYTE duck[] = { 0xD9, 0x44, 0x24, 0x04, 0xC3 };
    write_code(A_DIALOG_DUCK, duck, sizeof duck);

    /* New default music/sound level */
    BYTE ld[8] = { 0xF3, 0x0F, 0x10, 0x05 };
    *(DWORD *)(ld + 4) = (DWORD)&g_newDefault;
    write_code(A_DEF_SFX_LOAD, ld, 8);
    write_code(A_DEF_MUS_LOAD, ld, 8);

    /* Menu */
    write_rel(A_SND_ADDITEM_CALL, 0xE8, (void *)hk_AddSoundItem);
    write_rel(A_SND_SETINIT_CALL, 0xE8, (void *)hk_SetInitialSound);
    write_rel(A_SND_ATTACH_THUNK, 0xE9, (void *)hk_AttachSliders);

    oCatSetVolume = (tCatSetVolume)detour(A_CAT_SETVOLUME, 6, (void *)hk_CatSetVolume);
    write_ptr(A_SND_VTABLE + 0x90, (void *)hk_OnExit);
    write_ptr(A_SND_VTABLE + 0xD0, (void *)hk_Tick);
    oLocalize     = (tLocalize)detour(A_LOCALIZE, 9, (void *)hk_Localize);
    oApply        = (tApply)detour(A_APPLY_SETTINGS, 9, (void *)hk_Apply);

    CreateThread(NULL, 0, save_thread, NULL, 0, NULL);
    logf_("installed (voice slider %.3f, gain %.3f)", (double)g_voicePos, (double)g_voiceGain);
}

/* Writes the ini once the voice slider has been still for 0.5 s (file I/O only). */
static DWORD WINAPI save_thread(LPVOID p)
{
    (void)p;
    for (;;) {
        Sleep(250);
        if (g_dirty && GetTickCount() - g_changeTick > 500) {
            g_dirty = 0;
            save_ini();
            logf_("voice slider %.3f (gain %.3f) saved", (double)g_voicePos, (double)g_voiceGain);
        }
        static DWORD lastStat;
        if (g_debug && g_dspState == 1 && GetTickCount() - lastStat > 5000) {
            lastStat = GetTickCount();
            LONG n = InterlockedExchange(&g_dspCalls, 0);
            if (g_dspPeakIn > 0.0f)
                logf_("dialog DSP: %ld blocks, peak in %.3f -> out %.3f", (long)n,
                      (double)g_dspPeakIn, (double)g_dspPeakOut);
            g_dspPeakIn = g_dspPeakOut = 0.0f;
        }
    }
    return 0;
}

static DWORD WINAPI wait_thread(LPVOID p)
{
    (void)p;
    for (int i = 0; i < 600; i++) {                  /* up to 60 s for packed exes */
        Sleep(100);
        if (signatures_ok(0)) { install(); return 0; }
    }
    signatures_ok(1);
    logf_("unsupported Game-TS3.exe: mod not active");
    MessageBoxA(NULL, "Toy Story 3 Voice Volume mod: this Game-TS3.exe version is not supported.\n"
                      "The game will run without the voice slider. See TS3VoiceVolume.log.",
                "TS3 Voice Volume", MB_OK | MB_ICONWARNING);
    return 0;
}

BOOL WINAPI DllMain(HINSTANCE h, DWORD reason, LPVOID r)
{
    (void)r;
    if (reason == DLL_PROCESS_ATTACH) {
        g_self = h;
        DisableThreadLibraryCalls(h);
        GetModuleFileNameA(h, g_iniPath, MAX_PATH);
        char *dot = strrchr(g_iniPath, '.');
        if (dot) *dot = 0;
        snprintf(g_logPath, MAX_PATH, "%s.log", g_iniPath);
        strncat(g_iniPath, ".ini", MAX_PATH - strlen(g_iniPath) - 1);
        DeleteFileA(g_logPath);
        logf_("Toy Story 3 Voice Volume " MOD_VERSION);
        load_ini();
        if (signatures_ok(0)) install();
        else CreateThread(NULL, 0, wait_thread, NULL, 0, NULL);
    } else if (reason == DLL_PROCESS_DETACH) {
        if (g_dirty) save_ini();
    }
    return TRUE;
}
