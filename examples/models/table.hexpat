// Les octets 01 02 03 01 représentent le texte « AéA ».
padding codes[4] @ 0 [[hidden]];
builtin::hex::dec::EncodedString<codes, "01=A\n0203=é\n02=B"> texte @ 0;
builtin::std::print("Message = {}", texte);
