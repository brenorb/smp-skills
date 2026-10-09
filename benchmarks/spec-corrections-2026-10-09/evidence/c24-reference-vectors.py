"""Independent byte-string/hashlib reconstruction; never runs the bundled executable."""
import ast
import copy
import hashlib
import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
UPSTREAM = REPO / ".cache/upstream/shrincs-validation"
PIN = "9d3791a2331928d6596abf922c5125ffec58aeeb"


def encode(value, size):
    return value.to_bytes(size, "big")


def address(layer, tree_high, tree_low, kind, first, second, third):
    return b"".join(encode(x, n) for x, n in zip(
        (layer, tree_high, tree_low, kind, first, second, third),
        (4, 4, 8, 4, 4, 4, 4)))


def half_hash(data):
    return int.from_bytes(hashlib.sha256(data).digest()[:16], "big")


def load_proof(path):
    raw = json.loads(path.read_text())["PROOF"]["value"]
    mode = "stateful" if "Left(" in raw else "stateless"
    # The only syntax changes are eliminating the sum constructor and list marker.
    raw = raw.replace("Left(", "(").replace("Right(", "(").replace("list!", "")
    return mode, ast.literal_eval(raw)


def reconstruct(mode, proof):
    message, (seed, root), signature, other = proof
    prefix = encode(seed, 16) + bytes(48)
    diagnostics = {"digit_sums": []}

    def one_time(value, sig, key, layer, tree, chain_kind, leaf_kind, message_kind):
        _, counter, elements = sig
        digest = half_hash(address(layer, 0, tree, message_kind, key, 0, 0)
                           + encode(seed, 16) + encode(value, 16) + encode(counter, 4))
        digits = [(digest >> (126 - 2 * j)) & 3 for j in range(64)]
        diagnostics["digit_sums"].append(sum(digits))
        assert sum(digits) == 140, "digit sum"
        endpoints = []
        for j, (element, digit) in enumerate(zip(elements, digits)):
            for step in range(digit, 3):
                element = half_hash(prefix + address(layer, 0, tree, chain_kind, key, j, step)
                                    + encode(element, 16))
            endpoints.append(element)
        return half_hash(prefix + address(layer, 0, tree, leaf_kind, key, 0, 0)
                         + b"".join(encode(element, 16) for element in endpoints))

    if mode == "stateful":
        sig, path, key = signature
        digest = half_hash(address(0, 0, 0, 4, 0, 0, 0) + encode(sig[0], 32)
                           + encode(seed, 16) + encode(root, 16) + encode(message, 32))
        value = one_time(digest, sig, key, 0, 0, 0, 1, 3)
        height = 1 if key == 207 else (207 - key) % (1 << 32)
        is_right = key == 207
        diagnostics["key_index"] = key
        diagnostics["path_length"] = len(path)
        diagnostics["initial_height"] = height
        for sibling in path:
            left, right = (sibling, value) if is_right else (value, sibling)
            value = half_hash(prefix + address(0, 0, 0, 2, 0, height, 0)
                              + encode(left, 16) + encode(right, 16))
            height = (height + 1) % (1 << 32)
            is_right = True
        left, right = value, other
    else:
        (randomness, (first, fifth)), layers = signature
        digest = int.from_bytes(hashlib.sha256(address(0, 0, 0, 14, 0, 0, 0)
                    + encode(randomness, 32) + encode(seed, 16) + encode(root, 16)
                    + encode(message, 32)).digest(), "big")
        indices = [(digest >> (234 - 22 * j)) & 0x3fffff for j in range(6)]
        assert indices[5] == 0, "sixth index"
        word = (digest >> 96) & 0xffffffff
        combined = ((word << 4) % (1 << 32)) >> 8
        key, tree = combined & 4095, combined >> 12
        diagnostics.update(forest_indices=indices, combined_address=combined,
                           first_key_index=key, first_tree_address=tree)
        roots = []
        for j, (secret, path) in enumerate(first + fifth):
            index = indices[j]
            value = half_hash(prefix + address(0, 0, combined, 6, j, 0, index)
                              + encode(secret, 16))
            for height, sibling in enumerate(path, 1):
                left, right = (value, sibling) if index % 2 == 0 else (sibling, value)
                index //= 2
                value = half_hash(prefix + address(0, 0, combined, 7, j, height, index)
                                  + encode(left, 16) + encode(right, 16))
            roots.append(value)
        value = half_hash(prefix + address(0, 0, combined, 8, 0, 0, 0)
                          + b"".join(encode(v, 16) for v in roots))
        for layer, (sig, path) in enumerate(layers):
            value = one_time(value, sig, key, layer, tree, 10, 11, 13)
            index = key
            for height, sibling in enumerate(path, 1):
                left, right = (value, sibling) if index % 2 == 0 else (sibling, value)
                index //= 2
                value = half_hash(prefix + address(layer, 0, tree, 12, 0, height, index)
                                  + encode(left, 16) + encode(right, 16))
            key, tree = tree, (tree >> 12) & 4095
        left, right = other, value
    actual = half_hash(prefix + address(0, 0, 0, 16, 0, 0, 0)
                       + encode(left, 16) + encode(right, 16))
    return {"accepted": actual == root, "computed_root": f"{actual:032x}",
            "expected_root": f"{root:032x}", "diagnostics": diagnostics}


def rejected(mode, proof):
    try:
        result = reconstruct(mode, proof)
        return {"accepted": result["accepted"], "assertion_failure": None}
    except AssertionError as error:
        return {"accepted": False, "assertion_failure": str(error)}


def main():
    inputs = ["examples/shrincs/shrincs_main_stateful.wit",
              "examples/shrincs/shrincs_main_stateless.wit"]
    sources = ["types.simf", "utils.simf", "templates/array_map.simf",
               "shrincs/shrincs.simf", "shrincs/unbalanced_xmss.simf",
               "sphincs/sphincs.simf", "sphincs/sphincs_wots_tw.simf",
               "sphincs/sphincs_xmss.simf", "sphincs/fors.simf"]
    results = []
    mutations = []
    for name in inputs:
        mode, proof = load_proof(UPSTREAM / name)
        result = reconstruct(mode, proof)
        assert result["accepted"]
        results.append({"input": name, "mode": mode, **result})
        changed = (*proof[:3], proof[3] ^ 1)
        outcome = rejected(mode, changed)
        assert not outcome["accepted"]
        mutations.append({"input": name, "change": "flip low bit of unselected branch root", **outcome})
        if mode == "stateless":
            forest, layers = copy.deepcopy(proof[2])
            for layer in range(2):
                sig, path = layers[layer]
                layers[layer] = ((sig[0] ^ 1, sig[1], sig[2]), path)
            changed = (proof[0], proof[1], (forest, layers), proof[3])
            outcome = rejected(mode, changed)
            assert outcome["accepted"]
            mutations.append({"input": name, "change": "flip low bit of both unused tree-layer randomness fields", **outcome})
    output = {"reference_revision": PIN,
              "method": "Independent Python hashlib byte-string model; bundled executable not run. Fixture compatibility verifies ordinary-SHA interpretation, not equivalence for all proofs.",
              "execution_command": "python3 benchmarks/spec-corrections-2026-10-09/evidence/c24-reference-vectors.py",
              "sha256": {name: hashlib.sha256((UPSTREAM / name).read_bytes()).hexdigest()
                         for name in sources + inputs},
              "model_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "vectors": results, "mutations": mutations,
              "stateful_boundary_arithmetic": [
                  {"key_index": q, "initial_height": 1 if q == 207 else (207-q) % (1 << 32),
                   "initial_right": q == 207} for q in (0, 1, 206, 207, 208, 0xffffffff)]}
    target = Path(__file__).with_suffix(".json")
    target.write_text(json.dumps(output, indent=2) + "\n")
    print(json.dumps({"output": str(target), "vectors": results, "mutations": mutations}, indent=2))


if __name__ == "__main__":
    main()
