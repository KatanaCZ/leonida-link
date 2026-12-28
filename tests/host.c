/* Stands in for PengVIn and the game: checks the offsets src/pengvin/abi.rs relies on against PengVIn's own header, loads the
 * mod, starts its program as PengVIn would, and runs its frames. Usage: host <mod folder> <data folder> <out folder>.
 * It writes what the mod draws in <out>/frame and the markers of the game in <out>/map. Commands, a line each:
 * The mod draws its letters itself, as white pictures. Those are refused here until `letters 1`, so it gives the words to
 * PengVIn, which the test can read.
 *   letters <0|1>   key <vk>   notify <0|1>   player <x> <y>   ready <0|1>   run <0|1>   drop <n>
 *   find <hash>   lose <hash>   (what the player has: the game's own count of an item)
 * It stops when its input closes. */
#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/uio.h>
#include <unistd.h>
#include "../sdk/pengvin_mod.h"

static_assert(offsetof(pengvin_host_api_t, data_dir) == 40, "data_dir");
static_assert(offsetof(pengvin_host_api_t, ctx) == 56, "ctx");
static_assert(offsetof(pengvin_host_api_t, log) == 64, "log");
static_assert(offsetof(pengvin_host_api_t, actions) == 80, "actions");
static_assert(offsetof(pengvin_host_api_t, toast) == 72, "toast");
static_assert(offsetof(pengvin_host_api_t, config.ctx) == 96, "config");
static_assert(offsetof(pengvin_host_api_t, config.register_bool) == 104, "register_bool");
static_assert(offsetof(pengvin_host_api_t, config.get_bool) == 144, "get_bool");
static_assert(offsetof(pengvin_host_api_t, mod_dir) == 704, "mod_dir");
static_assert(offsetof(pengvin_host_api_t, programs) == 1200, "programs");
static_assert(offsetof(pengvin_mod_callbacks_t, shutdown) == 56, "shutdown");
static_assert(offsetof(pengvin_host_api_t, config.set_bool) == 152, "set_bool");
static_assert(offsetof(pengvin_host_api_t, natives.exists) == 216, "exists");
static_assert(offsetof(pengvin_host_api_t, natives.invoke) == 224, "invoke");
static_assert(offsetof(pengvin_host_api_t, memory.read) == 248, "read");
static_assert(offsetof(pengvin_host_api_t, hooks) == 304, "hooks");
static_assert(offsetof(pengvin_host_api_t, hooks.install_detour) == 336, "install_detour");
static_assert(offsetof(pengvin_host_api_t, input) == 368, "input");
static_assert(offsetof(pengvin_host_api_t, input.block_title) == 384, "block_title");
static_assert(offsetof(pengvin_host_api_t, actions_ext.format_binding) == 744, "format_binding");
static_assert(offsetof(pengvin_host_api_t, memory_ext) == 752, "memory_ext");
static_assert(offsetof(pengvin_host_api_t, memory_ext.output_size) == 800, "output_size");
static_assert(offsetof(pengvin_host_api_t, input_ext) == 1048, "input_ext");
static_assert(offsetof(pengvin_host_api_t, input_ext.block_key) == 1056, "block_key");
static_assert(offsetof(pengvin_host_api_t, input_ext.set_pad_keys) == 1096, "set_pad_keys");
static_assert(offsetof(pengvin_host_api_t, natives_ext) == 1104, "natives_ext");
static_assert(offsetof(pengvin_host_api_t, natives_ext.find_pattern_all) == 1128, "find_pattern_all");
static_assert(offsetof(pengvin_action_desc_t, callback) == 64, "action");
static_assert(offsetof(pengvin_overlay_t, text) == 48, "text");
static_assert(offsetof(pengvin_overlay_t, canvas_create) == 88, "canvas_create");
static_assert(offsetof(pengvin_overlay_t, canvas_destroy) == 112, "canvas_destroy");
static_assert(offsetof(pengvin_mod_callbacks_t, tick) == 16, "tick");
static_assert(offsetof(pengvin_mod_callbacks_t, on_key) == 32, "on_key");

static void on_log(uintptr_t ctx, pengvin_log_level_t level, pengvin_utf8_t text) {
    (void)ctx;
    printf("log %u: %.*s\n", level, (int)text.len, (const char *)text.data);
    fflush(stdout);
}

static void on_toast(uintptr_t ctx, pengvin_utf8_t text, uint32_t ms) {
    (void)ctx;
    printf("toast %u: %.*s\n", ms, (int)text.len, (const char *)text.data);
    fflush(stdout);
}

static pengvin_config_bool_fn on_change;
static pengvin_config_id_t register_bool(uintptr_t ctx, pengvin_utf8_t key, pengvin_utf8_t label, pengvin_utf8_t about,
                                         bool on, pengvin_config_bool_fn change, uintptr_t user) {
    assert(ctx == 7 && on && user == 0 && about.len > 0 && label.len > 0);
    assert(key.len == 13 && !memcmp(key.data, "notifications", 13));
    on_change = change;
    return 5;
}
static bool notifications = true;
static bool get_bool(uintptr_t ctx, pengvin_config_id_t id) { return ctx == 7 && id == 5 && notifications; }
static bool set_bool(uintptr_t ctx, pengvin_config_id_t id, bool on) {
    assert(ctx == 7 && id == 5);
    notifications = on;
    return true;
}

static pengvin_action_desc_t action;
static pengvin_action_id_t register_action(uintptr_t ctx, const pengvin_action_desc_t *desc) {
    assert(ctx == 8 && desc->size == sizeof *desc && desc->callback && desc->id.len == 4 && desc->consume && !desc->default_pad.buttons);
    action = *desc;
    return 6;
}
static size_t format_binding(uintptr_t ctx, pengvin_action_id_t id, uint8_t *out, size_t cap) {
    assert(ctx == 9 && id == 6 && cap >= 2);
    memcpy(out, "F8", 2);
    return 2;
}
static void output_size(uintptr_t ctx, uint32_t *w, uint32_t *h) { assert(ctx == 10); *w = 1920; *h = 1080; }

/* What the last frame kept from the game */
static int kept_keys;
static uint32_t kept_title;
static bool pad_keys;
static void block_key(uintptr_t ctx, uint8_t vk) { assert(ctx == 11 && vk); kept_keys++; }
static void block_title(uintptr_t ctx, uint32_t mask) { assert(ctx == 12); kept_title |= mask; }
static void set_pad_keys(uintptr_t ctx, bool on) { assert(ctx == 11); pad_keys = on; }

/* The game: its code, with the three places the mod looks for, the pool of its markers, and that of what its scripts hold,
   where each marker takes a place too */
#define ROOM 400u
#define RECORD 0x150u
#define ANY_TABLE 0xFFFFFFFEA5B67FD4ull
static struct {
    uint8_t code[0x3000];
    uint64_t pool_at, resources_at;
} image;
static struct { uint64_t entries; uint32_t entry, size, used; } pool, resources = {0, 0x50, 5000, 0};
static uint32_t held; /* by the scripts, besides markers */
static uint8_t records[ROOM][RECORD];
static struct { uint64_t head; uint32_t hash; } sprites[ROOM];
static struct { float x, y; uint32_t label, colour; bool menu_only; } marks[ROOM];
static uint32_t generation;
static float player[2];
static bool player_ready = true, in_tick;
static uint32_t joaat(const char *s) {
    uint32_t h = 0;
    for (; *s; s++) h += (uint8_t)*s, h += h << 10, h ^= h >> 6;
    h += h << 3, h ^= h >> 11;
    return h + (h << 15);
}

typedef struct entry { bool(__attribute__((ms_abi)) **functions)(const struct entry *, int, void *); const char *text; } entry_t;
typedef const entry_t *(__attribute__((ms_abi)) *lookup_t)(uint64_t *, uint32_t, uint8_t, uint64_t *);
static const entry_t *__attribute__((ms_abi)) game_lookup(uint64_t *table, uint32_t label, uint8_t exact, uint64_t *found) {
    (void)table, (void)label, (void)exact, (void)found;
    return NULL;
}
static lookup_t lookup = game_lookup;

static void make_game(void) {
    static const uint8_t pool_code[] = {0x4C, 0x8B, 0x35, 0, 0, 0, 0, 0x49, 0x8B, 0x56, 0x28, 0x89, 0xD9, 0x49, 0x8B, 0x3E, 0x81, 0xE1, 0xFF, 0xFF, 0xFF, 0x00, 0x8B};
    static const uint8_t resources_code[] = {0x48, 0x8B, 0x05, 0, 0, 0, 0, 0x8B, 0x48, 0x0C, 0x3B, 0x48, 0x10, 0x75, 0x05, 0x45, 0x31, 0xFF, 0xEB, 0x11};
    static const uint8_t text_code[] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78, 0xC5, 0xF9, 0x7F, 0x74, 0x24, 0x60, 0x4C, 0x89};
    memcpy(image.code + 0x1234, pool_code, sizeof pool_code);
    int32_t far = (int32_t)((uint8_t *)&image.pool_at - (image.code + 0x1234 + 7));
    memcpy(image.code + 0x1234 + 3, &far, 4);
    memcpy(image.code + 0x1ABC, resources_code, sizeof resources_code);
    far = (int32_t)((uint8_t *)&image.resources_at - (image.code + 0x1ABC + 7));
    memcpy(image.code + 0x1ABC + 3, &far, 4);
    memcpy(image.code + 0x2345, text_code, sizeof text_code);
    pool.entries = (uint64_t)(uintptr_t)records, pool.entry = RECORD, pool.size = ROOM;
    image.pool_at = (uint64_t)(uintptr_t)&pool, image.resources_at = (uint64_t)(uintptr_t)&resources;
}

static size_t find_pattern_all(uintptr_t ctx, uintptr_t start, size_t len, pengvin_utf8_t pattern, uintptr_t *out, size_t cap) {
    int want[64], n = 0;
    char text[256];
    size_t found = 0;
    assert(ctx == 13 && start == (uintptr_t)&image && len == sizeof image && pattern.len < sizeof text);
    memcpy(text, pattern.data, pattern.len), text[pattern.len] = 0;
    for (char *w = strtok(text, " "); w; w = strtok(NULL, " ")) want[n++] = *w == '?' ? -1 : (int)strtol(w, NULL, 16);
    for (size_t at = 0; at + (size_t)n <= len; at++) {
        int i = 0;
        while (i < n && (want[i] < 0 || ((uint8_t *)start)[at + (size_t)i] == want[i])) i++;
        if (i == n && found++ < cap) out[found - 1] = start + at;
    }
    return found;
}
static bool install_detour(uintptr_t ctx, uintptr_t target, const uint8_t *expected, size_t len, uintptr_t detour, uintptr_t *original) {
    assert(ctx == 14 && target == (uintptr_t)image.code + 0x2345 && len >= 5 && !memcmp((void *)target, expected, len));
    *original = (uintptr_t)game_lookup;
    lookup = (lookup_t)detour;
    puts("names ready");
    fflush(stdout);
    return true;
}
static bool mem_read(uintptr_t at, uint8_t *out, size_t len) {
    struct iovec to = {out, len}, from = {(void *)at, len};
    resources.used = held + pool.used;
    return process_vm_readv(getpid(), &to, 1, &from, 1, 0) == (ssize_t)len;
}

static uint8_t *record(uint64_t id) {
    uint32_t slot = (uint32_t)id >> 8;
    if (!id || slot >= ROOM || memcmp(records[slot] + 0x140, &(uint32_t){(uint32_t)id}, 4)) return NULL;
    return records[slot];
}
static uint32_t owned[64];
static bool native_exists(uint64_t hash) { return hash != 0; }
static bool native_invoke(uint64_t hash, const uint64_t *a, size_t n, uint64_t *out, size_t cap) {
    uint64_t r[2] = {0, 0};
    uint8_t *rec;
    assert(in_tick && cap == 2);
    switch (hash) {
    case 0x6471F11FF69D8A77: assert(n == 0); r[0] = player_ready ? 77 : 0; r[1] = r[0]; break;
    case 0x6C660BB25792A0F9: assert(n == 3 && a[0] == 77 && a[1] == 77); memcpy(r, player, 8); break;
    case 0x09692FFDAAB262AC: {
        uint32_t slot = 0, style = (uint32_t)a[0];
        assert(n == 3 && style == joaat("blip_style_pickup_object") && a[2] == 0);
        while (slot < ROOM && *(uint32_t *)(records[slot] + 0x140)) slot++;
        assert(slot < ROOM && held + pool.used < resources.size); /* the real game can crash */
        uint32_t id = slot << 8 | (++generation & 0x7F) | 0x80;
        memset(records[slot], 0, RECORD), memset(&marks[slot], 0, sizeof marks[slot]);
        memcpy(records[slot] + 0x140, &id, 4), memcpy(records[slot] + 0x88, &style, 4);
        memcpy(&marks[slot].x, &a[1], 8);
        pool.used++;
        r[0] = id;
        break;
    }
    case 0xB8555AB50D3C3625:
        assert(n == 1);
        if ((rec = record(*(uint64_t *)a[0]))) memset(rec, 0, RECORD), pool.used--, *(uint64_t *)a[0] = 0;
        break;
    case 0xF812ADA38B08B2CD: {
        assert(n == 3 && a[2] == 1 && (rec = record(a[0])));
        uint32_t slot = (uint32_t)a[0] >> 8;
        sprites[slot].hash = (uint32_t)a[1];
        *(uint64_t *)(rec + 0x128) = (uint64_t)(uintptr_t)&sprites[slot];
        break;
    }
    case 0x40E921D099D2C9B5:
        assert(n == 2 && record(a[0]));
        if ((uint32_t)a[1] == joaat("blip_modifier_pause_map_only")) marks[a[0] >> 8].menu_only = true;
        else if ((uint32_t)a[1] != 0x7B0A0257) marks[a[0] >> 8].colour = (uint32_t)a[1];
        r[0] = 1;
        break;
    case 0xDDBB343E2839E45E: assert(n == 2 && record(a[0])); marks[a[0] >> 8].label = (uint32_t)a[1]; break;
    case 0xB2C37E9607C2C225:
        assert(n == 1);
        for (int i = 0; i < 64; i++) r[0] |= owned[i] && owned[i] == a[0];
        break;
    default: assert(!"a native the mod should not call");
    }
    memcpy(out, r, sizeof r);
    return true;
}

static const char *text_of(uint32_t label) {
    uint64_t table = 0xFFFFFFFF00000000ull, found = 0;
    uint8_t out[0x20] = {0};
    const entry_t *e = lookup(&table, label, 0, &found);
    if (!e) return "?";
    assert(table == ANY_TABLE && found == ANY_TABLE && !e->functions[0](e, 0, out) && !e->functions[15](e, 0, out) && e->functions[1](e, 0, out));
    return *(const char **)(out + 0x18);
}

/* The screen */
static FILE *drawn;
static uint32_t canvases[64][2];
static void on_text(uintptr_t ctx, float x, float y, pengvin_utf8_t text, float scale, float r, float g, float b, float a, int32_t align) {
    assert(ctx == 15 && scale > 0 && r <= 1 && g <= 1 && b <= 1 && a <= 1 && x >= 0 && x <= 1920 && y >= 0 && y <= 1080);
    fprintf(drawn, "text\t%.0f\t%.0f\t%.2f\t%d\t%.*s\n", x, y, scale, align, (int)text.len, (const char *)text.data);
}
static uint32_t canvas_create(uintptr_t ctx, uint32_t w, uint32_t h) {
    assert(ctx == 15 && w && h);
    for (uint32_t i = 0; i < 64; i++) if (!canvases[i][0]) { canvases[i][0] = w, canvases[i][1] = h; return i + 1; }
    assert(!"canvases are never given back");
    return 0;
}
static bool letters;
static int32_t canvas_update(uintptr_t ctx, uint32_t id, const uint8_t *rgba, size_t len, uint32_t stride) {
    bool white = true;
    assert(ctx == 15 && rgba && stride == canvases[id - 1][0] * 4 && len == (size_t)stride * canvases[id - 1][1]);
    for (size_t i = 0; i < len; i += 4) white &= !rgba[i + 3] || (rgba[i] == 255 && rgba[i + 1] == 255 && rgba[i + 2] == 255);
    return !white || letters;
}
static int32_t canvas_draw(uintptr_t ctx, uint32_t id, float x, float y, float w, float h, float r, float g, float b, float a) {
    assert(ctx == 15 && canvases[id - 1][0] && r >= 0 && r <= 1 && g >= 0 && g <= 1 && b >= 0 && b <= 1 && a >= 0 && a <= 1);
    fprintf(drawn, "image\t%u\t%.0f\t%.0f\t%.0f\t%.0f\n", id, x, y, w, h);
    return 1;
}
static void canvas_destroy(uintptr_t ctx, uint32_t id) { assert(ctx == 15); canvases[id - 1][0] = 0; }

static void put_file(const char *folder, const char *name, const char *text) {
    char part[4096], path[4096];
    snprintf(part, sizeof part, "%s/%s.part", folder, name), snprintf(path, sizeof path, "%s/%s", folder, name);
    FILE *f = fopen(part, "w");
    assert(f);
    fputs(text, f), fclose(f);
    assert(!rename(part, path));
}

static int32_t run(uintptr_t ctx, const pengvin_program_run_t *run, pengvin_program_started_t *started) {
    int out[2];
    (void)ctx;
    if (run->size != sizeof *run || started->size != sizeof *started || run->argv[run->argc]) return EINVAL;
    if (run->flags != PENGVIN_PROGRAM_NETWORK) return EACCES;
    if (pipe2(out, O_CLOEXEC)) return errno;
    pid_t pid = fork();
    if (pid == 0) {
        dup2(run->input, 0);
        dup2(out[1], 1);
        execvp(run->argv[0], (char *const *)run->argv);
        _exit(127);
    }
    close(out[1]);
    started->pid = (uint32_t)pid;
    started->output = out[0];
    started->errors = -1;
    return 0;
}

static pengvin_utf8_t view(const char *s) {
    pengvin_utf8_t v = {(const uint8_t *)s, strlen(s)};
    return v;
}

int main(int argc, char **argv) {
    char path[4096], byte;
    assert(argc == 4);
    snprintf(path, sizeof path, "%s/libleonida_link.so", argv[1]);
    void *lib = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!lib) { fprintf(stderr, "%s\n", dlerror()); return 1; }
    pengvin_mod_entry_fn entry = (pengvin_mod_entry_fn)dlsym(lib, PENGVIN_MOD_ENTRY_SYMBOL);
    assert(entry);

    pengvin_host_api_t host = {0};
    pengvin_mod_callbacks_t callbacks = {0};
    host.abi_version = PENGVIN_MOD_ABI_VERSION;
    host.log = on_log;
    host.toast = on_toast;
    host.config.ctx = 7;
    host.config.register_bool = register_bool;
    host.config.get_bool = get_bool;
    host.config.set_bool = set_bool;
    host.actions.ctx = 8, host.actions.register_action = register_action;
    host.actions_ext.ctx = 9, host.actions_ext.format_binding = format_binding;
    host.memory_ext.ctx = 10, host.memory_ext.output_size = output_size;
    host.input_ext.ctx = 11, host.input_ext.block_key = block_key, host.input_ext.set_pad_keys = set_pad_keys;
    host.input.ctx = 12, host.input.block_title = block_title;
    host.natives_ext.ctx = 13, host.natives_ext.find_pattern_all = find_pattern_all;
    host.hooks.ctx = 14, host.hooks.install_detour = install_detour;
    host.natives.exists = native_exists, host.natives.invoke = native_invoke;
    host.memory.read = mem_read;
    make_game();
    host.title_base = (uintptr_t)&image, host.title_image_size = sizeof image;
    host.data_dir = view(argv[2]);
    host.mod_dir = view(argv[1]);
    host.programs.run = run;
    host.size = offsetof(pengvin_host_api_t, programs);
    assert(!entry(&host, &callbacks)); /* an older PengVIn is refused, not misread */
    host.size = sizeof host;
    assert(entry(&host, &callbacks));
    assert(callbacks.size == sizeof callbacks && callbacks.shutdown && callbacks.tick && callbacks.overlay && callbacks.on_key);
    assert(!callbacks.on_mouse && !callbacks.on_gamepad && action.callback && action.default_key.vk == PENGVIN_VK_F8 && pad_keys);

    pengvin_overlay_t surface = {0};
    surface.size = sizeof surface, surface.ctx = 15, surface.width = 1920, surface.height = 1080;
    surface.text = on_text;
    surface.canvas_create = canvas_create, surface.canvas_update = canvas_update;
    surface.canvas_draw = canvas_draw, surface.canvas_destroy = canvas_destroy;
    bool running = true, menu = false, closed = false;
    char line[256];
    size_t had = 0;
    for (uint32_t frame = 0; !closed; frame++) {
        struct pollfd input = {0, POLLIN, 0};
        while (poll(&input, 1, 0) > 0) {
            if (read(0, &byte, 1) <= 0) { closed = true; break; }
            if (byte != '\n') { assert(had < sizeof line - 1); line[had++] = byte; continue; }
            line[had] = 0, had = 0;
            float x, y;
            uint32_t item;
            int n;
            if (sscanf(line, "key %d", &n) == 1) {
                if (n == action.default_key.vk) menu = true; /* PengVIn keeps it, and tells the mod at the next frame */
                else {
                    bool ours = callbacks.on_key(callbacks.user, (uint8_t)n, true, 0, 0);
                    assert(callbacks.on_key(callbacks.user, (uint8_t)n, true, 1, 0) == ours);
                    assert(!callbacks.on_key(callbacks.user, (uint8_t)n, false, 0, 0));
                    printf("key %d %s\n", n, ours ? "kept" : "passed");
                    fflush(stdout);
                }
            } else if (sscanf(line, "notify %d", &n) == 1) notifications = n, on_change(0, 5, n); /* in PengVIn's settings */
            else if (sscanf(line, "player %f %f", &x, &y) == 2) player[0] = x, player[1] = y;
            else if (sscanf(line, "find %x", &item) == 1) { int i = 0; while (owned[i]) i++; owned[i] = item; }
            else if (sscanf(line, "lose %x", &item) == 1) { for (int i = 0; i < 64; i++) if (owned[i] == item) owned[i] = 0; }
            else if (sscanf(line, "ready %d", &n) == 1) player_ready = n;
            else if (sscanf(line, "letters %d", &n) == 1) letters = n;
            else if (sscanf(line, "held %d", &n) == 1) held = (uint32_t)n;
            else if (sscanf(line, "run %d", &n) == 1) running = n;
            else if (sscanf(line, "drop %d", &n) == 1) { /* another save: the game drops its markers */
                for (uint32_t i = 0; i < ROOM; i++) if (record(*(uint32_t *)(records[i] + 0x140))) memset(records[i], 0, RECORD), pool.used--;
            } else assert(!"a command");
        }
        if (running) {
            in_tick = true, kept_keys = 0, kept_title = 0;
            if (menu) action.callback(action.user, 6), menu = false;
            callbacks.tick(callbacks.user, frame, 0.01, player_ready);
            in_tick = false;
        }
        char *text;
        size_t size;
        drawn = open_memstream(&text, &size);
        callbacks.overlay(callbacks.user, &surface);
        fprintf(drawn, "kept\t%d\t%u\nnotifications\t%d\n", kept_keys, kept_title, notifications);
        fclose(drawn);
        put_file(argv[3], "frame", text);
        free(text);
        drawn = open_memstream(&text, &size);
        for (uint32_t i = 0; i < ROOM; i++)
            if (*(uint32_t *)(records[i] + 0x140))
                fprintf(drawn, "%s\t%.0f\t%.0f\t%08x\t%08x\t%s\n", text_of(marks[i].label), marks[i].x, marks[i].y, marks[i].colour, sprites[i].hash, marks[i].menu_only ? "menu" : "both");
        fclose(drawn);
        put_file(argv[3], "map", text);
        free(text);
        usleep(5000);
    }
    callbacks.shutdown(callbacks.user);
    sleep(1);
    return 0;
}
