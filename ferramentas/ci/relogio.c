// O relógio do Postgres adiantado ou atrasado, e só ele. A libfaketime também troca as esperas, e um sinal que chega no meio
// de uma vê a hora de verdade: o prazo de comando e o de trava nunca disparam. Aqui a espera e o que só conta para a frente
// ficam os do sistema. Quem monta e usa é noutra-data.sh. RELOGIO_ANDA diz quantos segundos.
#define _GNU_SOURCE
#include <stdlib.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static long anda;
__attribute__((constructor)) static void le(void) {
  const char *s = getenv("RELOGIO_ANDA");
  if (s) anda = atol(s);
}

int clock_gettime(clockid_t qual, struct timespec *t) {
  int r = (int)syscall(SYS_clock_gettime, qual, t);
  if (r == 0 && (qual == CLOCK_REALTIME || qual == CLOCK_REALTIME_COARSE)) t->tv_sec += anda;
  return r;
}
int gettimeofday(struct timeval *t, void *fuso) {
  (void)fuso;
  struct timespec a;
  int r = clock_gettime(CLOCK_REALTIME, &a);
  if (r == 0) *t = (struct timeval){a.tv_sec, a.tv_nsec / 1000};
  return r;
}
time_t time(time_t *t) {
  struct timespec a = {0, 0};
  clock_gettime(CLOCK_REALTIME, &a);
  if (t) *t = a.tv_sec;
  return a.tv_sec;
}
