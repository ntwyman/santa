# **🎄** Santa’s Express Delivery Challenge

## **📜** The Manifest (Input)

You will receive a non-empty string `S` representing the houses along Candy Cane Lane. Each character at **0-based index `i`** is a house located **`(i + 1) × 10` miles** from the North Pole workshop along a straight road.

Tokens consist exclusively of:

* **`'1'`–`'9'`**: The number of nice children at that house. Each child gets **1 present** (**5 lbs** each).  
* **`'C'`**: A naughty house. Gets a lump of **coal** (**2 lbs** total).

[Sample Input Available Here](https://drive.google.com/file/d/1wK7jJjIB6hCBmw157I3_rbwqzftjk6Al/view?usp=drive_link)

## **🛷** Sleigh Rules & Logistics

* **Weight Limit:** Santa’s sleigh can carry a maximum of **100 lbs** per trip.  
* **No Partial Deliveries:** A house can only be added to a trip if its **entire** order fits on the sleigh.  
* **Full Coverage:** Every house (index `0` through `len(S) - 1`) must be visited **exactly once**.  
* **Flight Speed:** Santa flies back and forth between the workshop and the houses at **1,200 mph**.  
* **Loading Time:** The loading elves take **3 minutes** to pack the sleigh before **every trip** (including the first).

## **🗺️** The Flight Plan (Output)

Return an **array of arrays of integers**, where each sub-array is a single trip containing the 0-based house indexes visited during that trip.

* *Example:* `[[0, 1, 2], [3, 4]]`

### **🏆** Winning Condition

All routes will be verified for valid weights and complete deliveries. The winning Elves are the ones whose route takes the **least total time**.

## **✨** Sample Manifests

* **`"21C441C"`** → `[[0, 1, 2, 3, 4, 5, 6]]`  
* **`"99999"`** → `[[4, 3], [2, 1], [0]]`

**May your coffee be strong, your code bug-free, and your routes fast. Go save Christmas\!** 🎅🎁

## Submit Your Solution

Please use the input file [Santa’s List](https://drive.google.com/file/d/18kjiva5iYqBPmeMJAgKvhyNnKd0MBKpx/view?usp=drive_link) in the challenge directory as the input for the final solution.

When completed; please upload your completed output as `first_last_solution.json` in the shared [Solutions Folder](https://drive.google.com/drive/folders/1Fs78TuAtZL9B4X4V_Mh7h1dgxKSw9e9G?usp=drive_link)

All solutions will be verified; results will be updated and stored in the [Results File](https://docs.google.com/spreadsheets/d/14Y4k2zpR2uGz3WLqKiohv40XjKpNqXoVxo3pgvH4iA0/edit?usp=sharing)

