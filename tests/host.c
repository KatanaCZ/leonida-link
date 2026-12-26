/* Stands in for PengVIn: checks the offsets src/pengvin.rs relies on against PengVIn's own header, loads the mod, and
 * starts its program as PengVIn would. Usage: host <mod folder> <data folder>; it stops when its input closes. */
#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include "../sdk/pengvin_mod.h"

static_assert(offsetof(pengvin_host_api_t, data_dir) == 40, "data_dir");
static_assert(offsetof(pengvin_host_api_t, ctx) == 56, "ctx");
static_assert(offsetof(pengvin_host_api_t, log) == 64, "log");
static_assert(offsetof(pengvin_host_api_t, actions) == 80, "actions");
static_assert(offsetof(pengvin_host_api_t, toast) == 72, "toast");
static_assert(offsetof(pengvin_host_api_t, config.ctx) == 120, "config");
static_assert(offsetof(pengvin_host_api_t, config.register_bool) == 128, "register_bool");
static_assert(offsetof(pengvin_host_api_t, config.get_bool) == 168, "get_bool");
static_assert(offsetof(pengvin_host_api_t, mod_dir) == 704, "mod_dir");
static_assert(offsetof(pengvin_host_api_t, programs) == 1200, "programs");
static_assert(offsetof(pengvin_mod_callbacks_t, shutdown) == 56, "shutdown");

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
static bool get_bool(uintptr_t ctx, pengvin_config_id_t id) { return ctx == 7 && id == 5; }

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
    assert(argc == 3);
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
    host.data_dir = view(argv[2]);
    host.mod_dir = view(argv[1]);
    host.programs.run = run;
    host.size = offsetof(pengvin_host_api_t, programs);
    assert(!entry(&host, &callbacks)); /* an older PengVIn is refused, not misread */
    host.size = sizeof host;
    assert(entry(&host, &callbacks));
    assert(callbacks.size == sizeof callbacks && callbacks.shutdown && !callbacks.tick && !callbacks.overlay);
    while (read(0, &byte, 1) > 0) if (byte == 'n') on_change(0, 5, false); /* the player turns them off */
    callbacks.shutdown(callbacks.user);
    sleep(1);
    return 0;
}
