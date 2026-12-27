# Somme des cinq premiers entiers positifs, en x86-64.
.text
.globl somme
somme:
    xor %eax, %eax
    mov $5, %ecx
encore:
    add %ecx, %eax
    dec %ecx
    jne encore
    ret
