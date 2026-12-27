// Compatibility algorithms absent from the Rust digest providers.
// Keep all ownership, exceptions and C++ types on this side of the ABI.
#include <cstdint>
#include <cstring>
#include <memory>
#include <vector>
#include <string>
#include <algorithm>
#include <limits>
#include "Utils/ArrayUtils.h"
#include "Crypto/SHA0.h"
#include "Crypto/SHA3.h"
#include "Crypto/Grindahl256.h"
#include "Crypto/Grindahl512.h"
#include "Crypto/Panama.h"
#include "Crypto/RadioGatun32.h"
#include "Crypto/RadioGatun64.h"
#include "Crypto/HAS160.h"
#include "Crypto/RIPEMD.h"
#include "Crypto/Snefru.h"
#include "Crypto/Haval.h"
#include "Hash32/AP.h"
#include "Hash32/BKDR.h"
#include "Hash32/Bernstein.h"
#include "Hash32/Bernstein1.h"
#include "Hash32/DEK.h"
#include "Hash32/DJB.h"
#include "Hash32/ELF.h"
#include "Hash32/FNV1a_32.h"
#include "Hash32/FNV32.h"
#include "Hash32/JS.h"
#include "Hash32/OneAtTime.h"
#include "Hash32/PJW.h"
#include "Hash32/Rotating.h"
#include "Hash32/RS.h"
#include "Hash32/SDBM.h"
#include "Hash32/ShiftAndXor.h"
#include "Hash32/SuperFast.h"
#include "Hash32/Jenkins3.h"
#include "Hash32/Murmur2_32.h"
#include "Hash32/MurmurHash3_x86_32.h"
#include "Hash64/FNV64.h"
#include "Hash64/FNV1a_64.h"
#include "Hash64/Murmur2_64.h"
#include "Hash128/MurmurHash3_x86_128.h"
#include "Hash128/MurmurHash3_x64_128.h"

namespace {
template <class T>
IHash seeded(uint64_t seed, size_t width) {
    auto state = std::make_shared<T>();
    HashLibByteArray data(width);
    for (size_t i = 0; i < width; ++i)
        data[i] = static_cast<uint8_t>(seed >> (8 * i));
    static_cast<IIHashWithKey&>(*state).SetKey(data);
    return state;
}

IHash create(const char* name, uint64_t seed) {
#define HASH(T) if (std::strcmp(name, #T) == 0) return std::make_shared<T>()
    HASH(SHA0);
    HASH(Keccak_288);
    HASH(Grindahl256);
    HASH(Grindahl512);
    HASH(Panama);
    HASH(RadioGatun32);
    HASH(RadioGatun64);
    HASH(HAS160);
    HASH(RIPEMD);
    HASH(Haval_5_256);
    HASH(Haval_3_128);
    HASH(AP);
    HASH(BKDR);
    HASH(Bernstein);
    HASH(Bernstein1);
    HASH(DEK);
    HASH(DJB);
    HASH(ELF);
    HASH(FNV1a_32);
    HASH(FNV32);
    HASH(JS);
    HASH(OneAtTime);
    HASH(PJW);
    HASH(Rotating);
    HASH(RS);
    HASH(SDBM);
    HASH(ShiftAndXor);
    HASH(SuperFast);
    HASH(FNV64);
    HASH(FNV1a_64);
#undef HASH
    if (!std::strcmp(name, "Snefru_8_128")) return std::make_shared<Snefru>(8, 16);
    if (!std::strcmp(name, "Snefru_8_256")) return std::make_shared<Snefru>(8, 32);
    if (!std::strcmp(name, "Jenkins3")) return std::make_shared<Jenkins3>(static_cast<int32_t>(seed));
    if (!std::strcmp(name, "Murmur2_32")) return seeded<Murmur2_32>(seed, 4);
    if (!std::strcmp(name, "Murmur2_64")) return seeded<Murmur2_64>(seed, 8);
    if (!std::strcmp(name, "MurmurHash3_x86_32")) return seeded<MurmurHash3_x86_32>(seed, 4);
    if (!std::strcmp(name, "MurmurHash3_x86_128")) return seeded<MurmurHash3_x86_128>(seed, 4);
    if (!std::strcmp(name, "MurmurHash3_x64_128")) return seeded<MurmurHash3_x64_128>(seed, 4);
    return {};
}
}

extern "C" IHash* hf_compat_new(const char* name, uint64_t seed) noexcept {
    try {
        auto state = create(name, seed);
        if (!state) return nullptr;
        state->Initialize();
        return new IHash(std::move(state));
    } catch (...) { return nullptr; }
}

extern "C" void hf_compat_drop(IHash* state) noexcept { delete state; }

extern "C" bool hf_compat_update(IHash* state, const uint8_t* src, size_t len) noexcept {
    try {
        if (len > 128 * 1024) return false;
        if (len) (*state)->TransformBytes(HashLibByteArray(src, src + len));
        return true;
    } catch (...) { return false; }
}

extern "C" size_t hf_compat_finish(IHash* state, uint8_t* dst, size_t capacity) noexcept {
    try {
        const auto result = (*state)->TransformFinal()->GetBytes();
        if (result.size() > capacity) return 0;
        std::copy(result.begin(), result.end(), dst);
        return result.size();
    } catch (...) { return 0; }
}
