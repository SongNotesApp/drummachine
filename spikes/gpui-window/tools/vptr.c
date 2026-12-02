// Throwaway test tool for the GPUI window spike: drives ONE virtual pointer (zwlr_virtual_pointer_v1) on the
// compositor named by WAYLAND_DISPLAY, from commands on stdin, so a button can be held across moves (a drag).
// Only meant for the private headless labwc started by scripts/run-labwc.sh. Commands, one per line:
//   abs X Y   move to X,Y (in a 1280x720 output)     rel DX DY   move relative
//   down      press the left button                  up          release it
//   click     press and release                      sleep MS
// Build: see scripts/run-labwc.sh.
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "wlr-virtual-pointer-unstable-v1-client-protocol.h"

static struct wl_seat *seat;
static struct zwlr_virtual_pointer_manager_v1 *mgr;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t ver) {
    if (!strcmp(iface, "wl_seat") && !seat) seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
    if (!strcmp(iface, "zwlr_virtual_pointer_manager_v1")) mgr = wl_registry_bind(r, name, &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void global_remove(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener rl = {global, global_remove};

static uint32_t now_ms(void) {
    struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

int main(void) {
    // Safety: only ever talk to a private test compositor. Refuse unless XDG_RUNTIME_DIR is one of run-labwc.sh's /tmp/dm-wl.* dirs,
    // so an inherited WAYLAND_DISPLAY / XDG_RUNTIME_DIR of the live session can never be driven.
    const char *rt = getenv("XDG_RUNTIME_DIR");
    if (!rt || strncmp(rt, "/tmp/dm-wl.", 11) != 0 || !getenv("WAYLAND_DISPLAY") || strcmp(getenv("WAYLAND_DISPLAY"), "wayland-0") != 0) {
        fprintf(stderr, "refusing: not a private /tmp/dm-wl.* compositor (XDG_RUNTIME_DIR=%s)\n", rt ? rt : "unset");
        return 3;
    }
    struct wl_display *dpy = wl_display_connect(NULL);
    if (!dpy) { fprintf(stderr, "no wayland display\n"); return 1; }
    struct wl_registry *reg = wl_display_get_registry(dpy);
    wl_registry_add_listener(reg, &rl, NULL);
    wl_display_roundtrip(dpy);
    if (!seat || !mgr) { fprintf(stderr, "compositor lacks wl_seat or zwlr_virtual_pointer_manager_v1\n"); return 2; }
    struct zwlr_virtual_pointer_v1 *p = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(mgr, seat);
    char line[128];
    while (fgets(line, sizeof line, stdin)) {
        int a, b;
        if (sscanf(line, "abs %d %d", &a, &b) == 2) {
            zwlr_virtual_pointer_v1_motion_absolute(p, now_ms(), a, b, 1280, 720);
            zwlr_virtual_pointer_v1_frame(p);
        } else if (sscanf(line, "rel %d %d", &a, &b) == 2) {
            zwlr_virtual_pointer_v1_motion(p, now_ms(), wl_fixed_from_int(a), wl_fixed_from_int(b));
            zwlr_virtual_pointer_v1_frame(p);
        } else if (!strncmp(line, "down", 4) || !strncmp(line, "click", 5)) {
            zwlr_virtual_pointer_v1_button(p, now_ms(), BTN_LEFT, WL_POINTER_BUTTON_STATE_PRESSED);
            zwlr_virtual_pointer_v1_frame(p);
            if (line[0] == 'c') {
                wl_display_flush(dpy); usleep(60000);
                zwlr_virtual_pointer_v1_button(p, now_ms(), BTN_LEFT, WL_POINTER_BUTTON_STATE_RELEASED);
                zwlr_virtual_pointer_v1_frame(p);
            }
        } else if (!strncmp(line, "up", 2)) {
            zwlr_virtual_pointer_v1_button(p, now_ms(), BTN_LEFT, WL_POINTER_BUTTON_STATE_RELEASED);
            zwlr_virtual_pointer_v1_frame(p);
        } else if (sscanf(line, "sleep %d", &a) == 1) {
            wl_display_flush(dpy); usleep(a * 1000);
        }
        wl_display_flush(dpy);
    }
    wl_display_roundtrip(dpy);
    zwlr_virtual_pointer_v1_destroy(p);
    wl_display_disconnect(dpy);
    return 0;
}
