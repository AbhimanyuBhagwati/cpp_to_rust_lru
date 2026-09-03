CXX      ?= g++
CXXFLAGS ?= -std=c++17 -O2 -Wall -Wextra

all: cpp

cpp: LRUCache.cpp
	$(CXX) $(CXXFLAGS) -o cpp LRUCache.cpp

run: cpp
	./cpp

# Build with AddressSanitizer + UBSan and run the built-in self-test.
test:
	$(CXX) -std=c++17 -g -fsanitize=address,undefined -o cpp_asan LRUCache.cpp
	./cpp_asan

clean:
	rm -f cpp cpp_asan

.PHONY: all run test clean
