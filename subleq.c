#include <stdlib.h>
#include <stdio.h>

void subleq(int *code)
{
	int ip = 0, a, b, c, nextIP;
	char ch;
	while(0 <= ip) {
		nextIP = ip + 3;
		a = code[ip];
		b = code[ip + 1];
		c = code[ip + 2];
		if(a == -1) {
			if (scanf("%c", &ch) == -1) {
				ch = -1;
			}
			code[b] = (int)ch;
		} else if(b == -1) {
			printf("%c", (char)code[a]);
		} else {
			code[b] -= code[a];
			if(code[b] <= 0)
				nextIP = c;
		}
		ip = nextIP;
	}
}

void
processFile(char *fileName)
{
	FILE *fp = fopen(fileName, "r");
	if(fp == NULL) {
		perror(fileName);
		exit(1);
	}

	/* Read numbers until the file runs out, doubling the buffer as it fills */
	size_t count = 0, capacity = 1024;
	int *dataSet = malloc(capacity * sizeof(int));
	int num;
	while(dataSet != NULL && fscanf(fp, "%d", &num) == 1) {
		if(count == capacity) {
			capacity *= 2;
			int *bigger = realloc(dataSet, capacity * sizeof(int));
			if(bigger == NULL)
				free(dataSet);
			dataSet = bigger;
			if(dataSet == NULL)
				break;
		}
		dataSet[count++] = num;
	}
	fclose(fp);
	if(dataSet == NULL) {
		fprintf(stderr, "%s: out of memory\n", fileName);
		exit(1);
	}

	subleq(dataSet);
	free(dataSet);
}

int
main(int argC, char *argV[])
{
	if(argC != 2)
		printf("Usage : %s <subleq code file>\n", argV[0]);
	else
		processFile(argV[1]);
	return 0;
}