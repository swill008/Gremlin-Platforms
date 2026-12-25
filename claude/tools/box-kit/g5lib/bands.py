import sys
sys.argv=[sys.argv[0], sys.argv[1]]
exec(open('make.py').read().split('S = 1.3')[0])
print(bands(620,1650,125,412)); print(bands(620,1650,625,818))
