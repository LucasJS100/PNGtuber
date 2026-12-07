# Limpa o ruído das renderizações e grava os fundos finais.
import cv2, sys, os
src, dst = sys.argv[1], sys.argv[2]
im = cv2.imread(src)
den = cv2.fastNlMeansDenoisingColored(im, None, 6, 6, 7, 21)
blur = cv2.GaussianBlur(den, (0, 0), 1.0)
sharp = cv2.addWeighted(den, 1.25, blur, -0.25, 0)
cv2.imwrite(dst, sharp, [cv2.IMWRITE_JPEG_QUALITY, 93] if dst.endswith(".jpg") else [])
print(dst)
