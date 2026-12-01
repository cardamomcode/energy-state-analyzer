// A production function with an inline test module: long tests, helper types, and `use super::*`.
pub fn run(value: i32) -> i32 {
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        seen: i32,
    }

    struct Stub {
        limit: i32,
    }

    impl Fake {
        fn seen(&self) -> i32 {
            self.seen
        }
    }

    impl Stub {
        fn limit(&self) -> i32 {
            self.limit
        }
    }

    #[test]
    fn case_0() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_1() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_2() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_3() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_4() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_5() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }

    #[test]
    fn case_6() {
        let step0 = run(0);
        let step1 = run(1);
        let step2 = run(2);
        let step3 = run(3);
        let step4 = run(4);
        let step5 = run(5);
        let step6 = run(6);
        let step7 = run(7);
        let step8 = run(8);
        let step9 = run(9);
        let step10 = run(10);
        let step11 = run(11);
        let step12 = run(12);
        let step13 = run(13);
        let step14 = run(14);
        let step15 = run(15);
        let step16 = run(16);
        let step17 = run(17);
        let step18 = run(18);
        let step19 = run(19);
        let step20 = run(20);
        let step21 = run(21);
        assert_eq!(step0, 0);
    }
}
