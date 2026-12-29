#include <stdint.h>
typedef int (*WangEntry)(int, char **);
__attribute__((used)) WangEntry volatile wang_user_entry = (WangEntry)(uintptr_t)1;
int main(int argc, char **argv) {
    WangEntry entry = wang_user_entry;
    return (uintptr_t)entry != 1 ? entry(argc,argv) : 127;
}
