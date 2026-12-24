/* The game's own reading of recorded plays, through the interface that a client uses (bb_ffi.h).
 * recorded-positions.test.js builds this and compares the viewer with it.
 * Standard input has, for each play: the file on one line, the number of times, and the times in
 * seconds from release. Standard output has a JSON list with one object for each play. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "bb_ffi.h"

static void stop(const char *why, const char *file) {
  fprintf(stderr, "%s: %s\n", why, file);
  exit(1);
}

static void text(const char *s) {
  putchar('"');
  for (; *s; s++) {
    if (*s == '"' || *s == '\\') putchar('\\');
    putchar(*s);
  }
  putchar('"');
}

static void point(const float p[3]) { printf("[%.9g,%.9g,%.9g]", p[0], p[1], p[2]); }

static uint8_t *load(const char *file, size_t *len) {
  FILE *f = fopen(file, "rb");
  if (!f) stop("cannot open", file);
  fseek(f, 0, SEEK_END);
  long size = ftell(f);
  rewind(f);
  uint8_t *bytes = size > 0 ? malloc((size_t)size) : NULL;
  if (!bytes || fread(bytes, 1, (size_t)size, f) != (size_t)size) stop("cannot read", file);
  fclose(f);
  *len = (size_t)size;
  return bytes;
}

int main(void) {
  char file[4096];
  int plays = 0, count;
  putchar('[');
  while (fgets(file, sizeof file, stdin)) {
    file[strcspn(file, "\n")] = 0;
    if (!*file) continue; /* the end of the last play's times */
    if (scanf("%d", &count) != 1) stop("no times for", file);
    size_t len;
    uint8_t *blob = load(file, &len);
    BbPlayInfo info;
    if (bb_timeline_info(blob, len, &info) != 1) stop("not a recorded play", file);
    printf("%s{\"index\":%u,\"batter\":%u,\"contact\":%.9g,\"pitchCall\":%u,\"calls\":%u,\"summary\":",
           plays++ ? "," : "", info.play_index, info.batter, info.contact_s, info.pitch_call, info.n_calls);
    text(info.summary);
    printf(",\"after\":{\"inning\":%u,\"top\":%s,\"outs\":%u,\"balls\":%u,\"strikes\":%u,\"bases\":%u,\"score\":[%u,%u]}",
           info.inning, info.top ? "true" : "false", info.outs, info.balls, info.strikes, info.bases,
           info.away_runs, info.home_runs);
    printf(",\"frames\":[");
    for (int i = 0; i < count; i++) {
      float t;
      BbFrame frame;
      if (scanf("%f", &t) != 1) stop("too few times for", file);
      if (bb_timeline_sample(blob, len, t, &frame) != 1) stop("no reading of", file);
      printf("%s{\"t\":%.9g,\"holder\":%d,\"ball\":", i ? "," : "", t, frame.holder);
      point(frame.ball);
      printf(",\"actors\":[");
      for (uint32_t a = 0; a < frame.n_actors; a++) {
        printf("%s[%u,", a ? "," : "", frame.actors[a].agent);
        point(frame.actors[a].pos);
        putchar(']');
      }
      printf("]}");
    }
    printf("]}");
    free(blob);
  }
  puts("]");
  return 0;
}
