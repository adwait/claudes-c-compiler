// Test 1: break at file scope
// break;  // MUST ERROR: break outside loop or switch

// Test 2: continue outside loop
void f() { continue; }  // MUST ERROR: continue outside loop

// Test 3: break in wrong context
void g() {
    int x;
    if (x) break;  // MUST ERROR: break not in loop/switch
}

// Test 4: continue in switch (common mistake)
//switch (x) {
//    case 1: continue;  // MUST ERROR: continue not in loop
//}

int main () {
 return 0;
}
