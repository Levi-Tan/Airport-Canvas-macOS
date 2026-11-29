#ifndef AIRPORT_CORE_H
#define AIRPORT_CORE_H
// Each returned UTF-8 string must be released with ac_string_free.
void *ac_new(void);
void ac_free(void *engine);
char *ac_request(void *engine, const char *request_json);
void ac_string_free(char *string);
#endif
