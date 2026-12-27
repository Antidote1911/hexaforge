// The caller owns a single decoder. No Capstone struct crosses the ABI boundary.
#include <capstone/capstone.h>
#include <stdlib.h>
#include <stdio.h>

struct decoder {
    csh handle;
    cs_insn *instruction;
};

struct decoder *hf_arch_open(unsigned family, unsigned variant, int big) {
    cs_arch arch;
    cs_mode mode = CS_MODE_LITTLE_ENDIAN;
    switch (family) {
    case 0: arch = CS_ARCH_WASM; break;
    case 1: arch = CS_ARCH_ALPHA; break;
    case 2:
        arch = CS_ARCH_HPPA;
        mode = variant == 0 ? CS_MODE_HPPA_11 : variant == 1 ? CS_MODE_HPPA_20 : CS_MODE_HPPA_20W;
        break;
    case 3:
        arch = CS_ARCH_LOONGARCH;
        mode = variant == 0 ? CS_MODE_LOONGARCH64 : CS_MODE_LOONGARCH32;
        break;
    case 4:
        arch = CS_ARCH_XTENSA;
        mode = variant == 0 ? CS_MODE_XTENSA_ESP32 : variant == 1 ? CS_MODE_XTENSA_ESP32S2 : CS_MODE_XTENSA_ESP8266;
        break;
    case 5: arch = CS_ARCH_ARC; break;
    default: return NULL;
    }
    if (big) mode |= CS_MODE_BIG_ENDIAN;
    struct decoder *d = calloc(1, sizeof(*d));
    if (d == NULL) return NULL;
    if (cs_open(arch, mode, &d->handle) != CS_ERR_OK) {
        free(d);
        return NULL;
    }
    d->instruction = cs_malloc(d->handle);
    if (d->instruction == NULL) {
        cs_close(&d->handle);
        free(d);
        return NULL;
    }
    return d;
}

size_t hf_arch_next(struct decoder *d, const uint8_t *bytes, size_t count,
                    uint64_t address, char *out, size_t capacity) {
    size_t left = count;
    if (!cs_disasm_iter(d->handle, &bytes, &left, &address, d->instruction)) return 0;
    const cs_insn *insn = d->instruction;
    int n = snprintf(out, capacity, "%s%s%s", insn->mnemonic,
                     insn->op_str[0] ? " " : "", insn->op_str);
    return n <= 0 || (size_t)n >= capacity || left > count ? 0 : count - left;
}

void hf_arch_close(struct decoder *d) {
    cs_free(d->instruction, 1);
    cs_close(&d->handle);
    free(d);
}
