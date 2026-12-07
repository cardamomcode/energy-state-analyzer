// A function's parameters are those of its own declarator. A parameter list in the return type
// or in the body belongs to another callable.
#include <functional>

// Positive: six parameters, though the return type holds a list of two.
std::function<bool(int, int)> make_comparator(int low, int high, int step, int bias, int scale,
                                              int limit) {
    return nullptr;
}

// Negative: two parameters; the list of six is in the return type.
std::function<void(int, int, int, int, int, int)> make_sink(int first, long second) {
    return nullptr;
}

// Negative: one parameter of the function itself; the second list is the returned pointer's.
int (*pick_handler(int which))(int, int, int, int, int, int) {
    return nullptr;
}

// Positive: a parameter that is a function pointer is still one parameter of six.
void for_each_pair(void (*visit)(int, int), int a, int b, int c, int d, int e) {}

int run() {
    // Negative: a lambda without a declarator takes nothing; the list of six is the inner
    // lambda's, which is reported on its own.
    auto outer = [] {
        return [](int a, int b, int c, int d, int e, int f) { return a; };
    };
    return 0;
}
