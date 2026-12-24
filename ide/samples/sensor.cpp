#include <iostream>

constexpr double volts(int raw) {
    return 3.3 * raw / 4095.0;
}

int main() {
    std::cout << volts(2048) << " V\n";
}
