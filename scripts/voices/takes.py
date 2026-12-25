"""Speaks the same line several times at once, for `story.py`.

`Speaker` in speak.py says one line after the other. A film wants many takes of each line to choose
from, and those can share much of the work. Every take has a seed of its own, and what comes back is
exactly what the model made: 48 000 samples a second.
"""

import numpy as np

from speak import Speaker

# How many samples a second it makes.
RATE = 48_000
# How many steps the sound of each moment is worked out in. More make it cleaner and take longer.
STEPS = 9
# How many parts of sound, of which there are 25 a second, are made audible at once.
PIECE = 72


class Actor(Speaker):
    def __init__(self, folder):
        super().__init__(folder)
        from mlx.utils import tree_map

        # Chips before the M3 only imitate the numbers this part is written in, and are quicker with these.
        mx, part = self.mx, self.model.feat_decoder.estimator
        part.update(tree_map(lambda it: it.astype(mx.float16) if mx.issubdtype(it.dtype, mx.floating) else it, part.parameters()))
        mx.eval(part.parameters())

    def takes(self, text, how, seeds, sample=None, words=None, closely=2.0, steps=STEPS, longest=14.0):
        """One take of a line for every seed, each as an array of samples.

        `how` says in words what the voice is like, or how the line is said. `sample` is the
        recording whose voice speaks. With its `words`, the line goes on right where the sample
        ends, in the same mood, and `how` is not listened to."""
        import mlx.nn as nn

        mx, model = self.mx, self.model
        spoken = f"{words} {text}" if words else f"({how}){text}" if how else text
        feats, is_word, is_sound = self._before(spoken, sample, bool(words))
        # What all takes have in common is worked out once.
        hidden, cache = model.base_lm(is_word[0] + is_sound[0])
        hidden = model.fsq_layer(hidden) * is_sound[1] + hidden * is_word[1]
        rest, rest_cache = model.residual_lm(model.fusion_concat_proj(mx.concatenate([hidden, is_sound[0]], axis=-1)))
        chosen = lambda it, rows: it[mx.array(rows)]
        caches = lambda rows: [[tuple(chosen(it, rows) for it in layer) for layer in one] for one in (cache, rest_cache)]
        first = [0] * len(seeds)
        now, then, before = (chosen(it, first) for it in (hidden[:, -1, :], rest[:, -1, :], feats[:, -1, :, :]))
        cache, rest_cache = caches(first)
        keys, goes_on = [mx.random.key(it) for it in seeds], list(range(len(seeds)))
        times, parts = self._times(steps), [[] for _ in seeds]
        size = model.patch_size
        for step in range(int(longest * 16_000 / (size * model.audio_vae.chunk_size))):
            noise = []
            for index in goes_on:
                keys[index], own = mx.random.split(keys[index])
                noise.append(mx.random.normal((1, model.feat_dim, size), key=own))
            towards = mx.concatenate([model.lm_to_dit_proj(now), model.res_to_dit_proj(then)], axis=-1)
            made = model.feat_decoder.solve_euler(
                *(it.astype(mx.float16) for it in (mx.concatenate(noise), times, towards, before.transpose(0, 2, 1))),
                cfg_value=closely,
            )
            made = made.transpose(0, 2, 1).astype(self._kind)
            stops = mx.argmax(model.stop_head(nn.silu(model.stop_proj(now))), axis=-1)
            mx.eval(made, stops)
            for row, index in enumerate(goes_on):
                parts[index].append(made[row : row + 1])
            left = [row for row, stop in enumerate(np.array(stops)) if step <= 2 or not stop]
            if not left:
                break
            if len(left) < len(goes_on):
                goes_on, made = [goes_on[row] for row in left], chosen(made, left)
                cache, rest_cache = caches(left)
            felt = self._felt(made[:, None, :, :])
            hidden, cache = model.base_lm(inputs_embeds=felt, cache=cache)
            now = model.fsq_layer(hidden[:, -1, :])
            rest, rest_cache = model.residual_lm(
                inputs_embeds=model.fusion_concat_proj(mx.concatenate([now[:, None, :], felt], axis=-1)), cache=rest_cache
            )
            then, before = rest[:, -1, :], made
            mx.eval(now, then, cache, rest_cache)
        del cache, rest_cache
        mx.clear_cache()
        # A take that goes on after its sample needs the end of that sample to begin smoothly.
        lead = feats[:, -3:, :, :].reshape(1, -1, model.feat_dim).astype(self._kind) if words else None
        return [self._sound(mx.concatenate(it, axis=1), lead) for it in parts]

    def _sound(self, one, lead=None):
        """The sound itself, worked out in pieces of three seconds, which takes a third of the memory
        that all at once would. What came up to 1.4 seconds before is all that a piece depends on."""
        mx, vae = self.mx, self.model.audio_vae
        first = 0 if lead is None else lead.shape[1]
        one = one if lead is None else mx.concatenate([lead, one], axis=1)
        pieces = []
        for begin in range(first, one.shape[1], PIECE):
            known, end = max(begin - PIECE // 2, 0), min(begin + PIECE, one.shape[1])
            sound = vae.decode(one[:, known:end]).flatten().astype(mx.float32)
            pieces.append(np.array(sound)[(begin - known) * vae.decode_chunk_size : (end - known) * vae.decode_chunk_size])
            mx.clear_cache()
        return np.concatenate(pieces)

    def _felt(self, feats):
        """What the model makes of sound."""
        return self.model.enc_to_lm_proj(self.model.feat_encoder(feats.astype(self._kind)))

    def _times(self, steps):
        """The steps from noise to sound, closer to each other at the beginning."""
        line = self.mx.linspace(1, 0, steps + 1)
        return line + self.mx.cos(np.pi / 2 * line) - 1 + line

    def _before(self, text, sample, goes_on):
        """All that the model is told before it speaks: the sample, the text, and for a line that
        goes on after the sample the sample once more. Words and sound come apart, each with a mask."""
        mx, model = self.mx, self.model
        nothing = lambda count: mx.zeros((count, model.patch_size, model.audio_vae.latent_dim))
        tokens, feats, sounds = [], [], []

        def add(token, feat=None):
            tokens.append(mx.array(token, dtype=mx.int32))
            feats.append(nothing(len(token)) if feat is None else feat)
            sounds.extend([feat is not None] * len(token))

        if sample:
            known = model._encode_wav(str(sample), padding_mode="right")
            add([model.ref_audio_start_token])
            add([0] * known.shape[0], known)
            add([model.ref_audio_end_token])
        add(model._tokenize(text) + [model.audio_start_token])
        if goes_on:
            known = model._encode_wav(str(sample), padding_mode="left")
            add([0] * known.shape[0], known)
        language = model.args.lm_config
        embeds = model.base_lm.embed_tokens(mx.concatenate(tokens)[None]) * (language.scale_emb if language.use_mup else 1.0)
        self._kind = embeds.dtype
        feats, heard = mx.concatenate(feats)[None], mx.array(sounds)[None, :, None].astype(self._kind)
        return feats, ((1 - heard) * embeds, 1 - heard), (heard * self._felt(feats), heard)
